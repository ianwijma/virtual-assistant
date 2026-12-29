import { SetupScreen, WaitingPane } from "@heem/app-frame/setup-screens";
import type { Bridge, WaitingRegistration } from "@heem/bridge";
import type { SavedCopyOpenFailure } from "@heem/bridge/saved-copy-worker";
import { OutOfReachBanner } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { CoreEvents } from "./bridge";
import type { BrowserPlatform } from "./browserPlatform";
import { type Connection, FirstScreen } from "./FirstScreen";
import {
  CouldNotStart,
  Damaged,
  FinishSetUp,
  NotApproved,
  NotSaved,
  OutOfReach,
} from "./messages";
import { followSignIn, type Session, type View } from "./session";
import type { TabPlace } from "./tabPlace";

/** How long the first welcome may take, as in the admin panel. */
export const START_WAIT_MS = 15_000;

/** The core of the web app, and what clears its copy without one. */
export type WebAppCore = {
  open: (events: CoreEvents) => Promise<Bridge>;
  /** Rejects when the browser did not clear it. */
  clearCopy: () => Promise<void>;
};

/** Why there is no core any more. Only loading the page anew gives another. */
type Ended = "broken" | "not_saved" | "damaged";

const endedBy: Record<
  Exclude<SavedCopyOpenFailure["reason"], "place_taken">,
  Ended
> = {
  full: "not_saved",
  no_storage: "not_saved",
  damaged: "damaged",
  other: "broken",
};

/**
 * The web app on one core, in the tab that has the place. The core connects by
 * itself, and again after the connection was lost. Removing this closes the
 * bridge, which ends the core.
 */
export function WebApp({
  turn,
  place,
  core,
  platform,
}: {
  turn: number;
  place: TabPlace;
  core: WebAppCore;
  platform: BrowserPlatform;
}) {
  const { loadAnew } = platform;
  const [householdName, setHouseholdName] = useState<string>();
  const [connection, setConnection] = useState<Connection>("connecting");
  const [view, setView] = useState<View>({ at: "starting" });
  const [isUpdateNeeded, setIsUpdateNeeded] = useState(false);
  const [ended, setEnded] = useState<Ended>();
  const [bridge, setBridge] = useState<Bridge>();
  const session = useRef<Session>(undefined);

  useEffect(() => {
    let isDone = false;
    let opened: Bridge | undefined;
    // For good: a closed bridge is not heard any more and sends nothing more.
    // False when it was closed before.
    const end = () => {
      if (isDone) return false;
      isDone = true;
      opened?.close();
      return true;
    };
    const endWith = (why: Ended) => {
      if (!end()) return;
      // A damaged copy is cleared here, so no other tab opens it meanwhile.
      if (why !== "damaged") place.free(turn);
      setEnded(why);
    };
    const breakDown = () => endWith("broken");
    // The place says what comes next: a new core here, or the other tab.
    const copyTaken = () => {
      if (end()) place.lost(turn);
    };
    core
      .open({
        onBroken: breakDown,
        onOpenFailed: ({ reason }) => {
          if (reason === "place_taken") copyTaken();
          else endWith(endedBy[reason]);
        },
        // Another person took over this browser.
        onStartAgain: () => {
          if (end()) platform.loadAnew();
        },
        onStartAgainFailed: () => endWith("not_saved"),
      })
      .then((bridge) => {
        if (isDone) {
          bridge.close();
          return;
        }
        opened = bridge;
        bridge.on("device_copy.save_failed", ({ reason }) => {
          if (reason === "place_taken") copyTaken();
        });
        session.current = followSignIn(bridge, platform, {
          show: (next) => {
            if (!isDone) setView(next);
          },
          onConnection: (name) => {
            if (name !== undefined) setHouseholdName(name);
            setConnection(name === undefined ? "away" : "connected");
            if (name !== undefined) setIsUpdateNeeded(false);
          },
          onUpdateNeeded: () => {
            setConnection("away");
            setIsUpdateNeeded(true);
          },
          onUnreadable: breakDown,
        });
        setBridge(bridge);
      }, breakDown);
    const deadline = setTimeout(
      () => setConnection((now) => (now === "connecting" ? "silent" : now)),
      START_WAIT_MS,
    );
    return () => {
      clearTimeout(deadline);
      end();
    };
  }, [core, platform, place, turn]);

  if (ended === "damaged") {
    return (
      <Damaged
        onTryAgain={loadAnew}
        onReset={async () => {
          await core.clearCopy();
          loadAnew();
        }}
      />
    );
  }
  if (ended === "not_saved") return <NotSaved onTryAgain={loadAnew} />;

  if (ended === "broken") return <CouldNotStart onTryAgain={loadAnew} />;

  const tryAgain = () => {
    // The server has the page that fits it.
    if (isUpdateNeeded || connection === "silent") loadAnew();
    else bridge?.send("session.connect", { address: window.location.host });
  };
  const isAway = connection === "away" || connection === "silent";

  if (view.at === "first") {
    return (
      <FirstScreen
        householdName={householdName}
        connection={connection}
        setUpAs={view.setUpAs}
        onTryAgain={tryAgain}
      />
    );
  }
  if (view.at === "waiting") {
    return (
      <WaitingPane
        step={view.steps - 1}
        steps={view.steps}
        notice={isAway ? <OutOfReachBanner onTryAgain={tryAgain} /> : undefined}
        problem={
          view.isWithdrawalLost && !isAway
            ? "Home did not answer. Try again."
            : undefined
        }
        // Only home can take the request back.
        onStartOver={
          connection === "connected" && view.isAnnounced
            ? () => session.current?.startOver()
            : undefined
        }
      />
    );
  }
  if (view.at === "finish_set_up") {
    return (
      <FinishSetUp
        openPage={platform.openPage}
        loadAnew={loadAnew}
        onLookAgain={() => session.current?.lookAgain()}
      />
    );
  }
  // A set-up on a page that does not fit the server cannot go on.
  if (view.at === "out_of_reach" || (view.at === "set_up" && isUpdateNeeded)) {
    return <OutOfReach onTryAgain={tryAgain} />;
  }
  if (view.at === "not_saved") {
    return (
      <NotSaved
        isTrying={view.isTrying}
        onTryAgain={() => session.current?.saveAgain()}
      />
    );
  }
  if (view.at === "refused") {
    return (
      <NotApproved
        why={view.why}
        onStartOver={() => session.current?.startOver()}
      />
    );
  }
  if (view.at === "set_up" && bridge) {
    return (
      <SetUp
        bridge={bridge}
        onWaiting={(registration, steps) =>
          session.current?.keepWaiting(registration, steps)
        }
      />
    );
  }
  if (connection === "silent") return <OutOfReach onTryAgain={tryAgain} />;
  return <FirstScreen connection="connecting" onTryAgain={tryAgain} />;
}

/**
 * A browser that is not set up. What comes before the welcome goes here, as a
 * pane of its own in place of `SetupScreen`: "Heem on the Home Screen", for
 * Safari on an iPhone.
 */
function SetUp(props: {
  bridge: Bridge;
  onWaiting: (registration: WaitingRegistration, steps: number) => void;
}) {
  return (
    <SetupScreen
      bridge={props.bridge}
      walk={false}
      onWaiting={props.onWaiting}
      // `followSignIn` hears that the sign-in is stored, and opens the app.
      onFinished={() => {}}
    />
  );
}
