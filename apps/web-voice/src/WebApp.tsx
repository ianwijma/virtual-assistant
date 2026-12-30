import { startAppFrame } from "@heem/app-frame";
import { type AppPlatform, PlatformProvider } from "@heem/app-frame/platform";
import { SetupScreen, WaitingPane } from "@heem/app-frame/setup-screens";
import type { Bridge, WaitingRegistration } from "@heem/bridge";
import type {
  SavedCopyBridge,
  SavedCopyOpenFailure,
} from "@heem/bridge/saved-copy-worker";
import { OutOfReachBanner } from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import type { CoreEvents } from "./bridge";
import { type BrowserPlatform, platformOfFrame } from "./browserPlatform";
import { capabilities } from "./browserPlatform/capabilities";
import { type Connection, FirstScreen } from "./FirstScreen";
import {
  CouldNotStart,
  Damaged,
  FinishSetUp,
  NotApproved,
  NotCleared,
  NotSaved,
  OutOfReach,
} from "./messages";
import { PersonalApp } from "./PersonalApp";
import { clearBrowser, isResetNoted, noteReset } from "./reset/clearBrowser";
import { createResetRules } from "./reset/resetRules";
import { SettingsPage } from "./SettingsPage";
import { followSignIn, type Session, type SetUpAs, type View } from "./session";
import { type BrowserSound, createBrowserSound } from "./sound/browserSound";
import { keepsMicrophone } from "./sound/keepsMicrophone";
import { browserSoundDevices } from "./sound/soundDevices";
import type { TabPlace } from "./tabPlace";

/** How long the first welcome may take, as in the admin panel. */
export const START_WAIT_MS = 15_000;

/** The core of the web app, and what clears its copy without one. */
export type WebAppCore = {
  open: (events: CoreEvents) => Promise<SavedCopyBridge>;
  /** Rejects when the browser did not clear it. */
  clearCopy: () => Promise<void>;
  /** Home is in reach: keep what `clearCopy` needs without home, if missing. */
  prepareClearing: () => void;
};

/** Why there is no core any more. Only loading the page anew gives another. */
type Ended = "broken" | "not_saved" | "not_cleared" | "damaged";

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
  const { loadAnew, forgetPerson } = platform;
  const [householdName, setHouseholdName] = useState<string>();
  const [connection, setConnection] = useState<Connection>("connecting");
  const [view, setView] = useState<View>({ at: "starting" });
  const [isUpdateNeeded, setIsUpdateNeeded] = useState(false);
  const [ended, setEnded] = useState<Ended>();
  // `wiring`: what the frame keeps on this core. It holds the one reset runner.
  const [opened, setOpened] = useState<{
    bridge: Bridge;
    wiring: ReturnType<typeof startAppFrame>;
    framePlatform: AppPlatform;
    sound: BrowserSound;
  }>();
  // Set while home has this browser signed in on the open connection.
  const [signedInDevice, setSignedInDevice] = useState<string>();
  // As the first screen last had it, for a clearing that outlives that screen.
  const [setUpAs, setSetUpAs] = useState<SetUpAs>();
  // Of a household browser: the frame has its own.
  const [isInSettings, setIsInSettings] = useState(false);
  // The core is closed for a reset or a sign-out.
  const [isClearing, setIsClearing] = useState(false);
  const session = useRef<Session>(undefined);
  const isRemoved = useRef(false);

  /**
   * For a reset, a sign-out and a damaged copy. The page then sets up anew. A tab
   * that lost its place clears nothing: the note tells the tab that has it.
   */
  const clearAndLoadAnew = useCallback(async () => {
    if (!(await place.has(turn))) {
      throw new Error("another tab has the web app");
    }
    await clearBrowser(core.clearCopy, forgetPerson);
    if (isRemoved.current) return;
    loadAnew();
  }, [core, loadAnew, forgetPerson, place, turn]);

  useEffect(() => {
    let isDone = false;
    let isClosedToClear = false;
    let isHousehold = false;
    let bridge: Bridge | undefined;
    let sound: BrowserSound | undefined;
    isRemoved.current = false;
    const resetRules = createResetRules({
      isHousehold: () => isHousehold,
      // Answered only by `session.connect_failed`, of this one attempt.
      connectAfresh: async () =>
        bridge?.request("session.connect", { address: window.location.host }),
      hasPlace: () => place.has(turn),
      note: noteReset,
    });
    // For good: a closed bridge is not heard any more and sends nothing more.
    // False when it was closed before.
    const end = () => {
      if (isDone) return false;
      isDone = true;
      // First, so that the microphone's way to the core ends while it is there.
      sound?.close();
      bridge?.close();
      resetRules.stop();
      return true;
    };
    /** Close the core and keep the place, to clear the browser. */
    const closeToClear = () => {
      if (!end()) return;
      isClosedToClear = true;
      setIsClearing(true);
    };
    const endWith = (why: Ended) => {
      // A reset that is noted needs no core: it goes on, and says how it ends.
      if (resetRules.isNoted()) {
        closeToClear();
        return;
      }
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
    // Once it has closed the core itself, this may be tried again.
    const restart = async () => {
      closeToClear();
      if (!isClosedToClear) throw new Error("the core ended before the reset");
      await clearAndLoadAnew();
    };
    const openCore = async () => {
      if (isResetNoted()) {
        try {
          await clearBrowser(core.clearCopy, forgetPerson);
        } catch (error) {
          console.warn("web app: the reset is still not finished", error);
          endWith("not_cleared");
        }
        if (isDone) return undefined;
      }
      return core.open({
        onBroken: breakDown,
        onOpenFailed: ({ reason }) => {
          if (reason === "place_taken") copyTaken();
          else endWith(endedBy[reason]);
        },
        // Another person took over this browser.
        onStartAgain: () => {
          if (!end()) return;
          void forgetPerson().then(loadAnew);
        },
        onStartAgainFailed: () => {
          // The person loads anew by hand, long after this.
          if (!isDone) void forgetPerson();
          endWith("not_saved");
        },
        onOwnRemoval: resetRules.onOwnRemoval,
      });
    };
    openCore().then((openedBridge) => {
      if (!openedBridge) return;
      if (isDone) {
        openedBridge.close();
        return;
      }
      // Its bridge is the one for everything from here on: it has to see each
      // message of a call. Outside a call it does nothing.
      sound = createBrowserSound({
        bridge: openedBridge,
        core: openedBridge.sound,
        devices: browserSoundDevices,
        page: document,
        capabilities,
        keepsMicrophone: keepsMicrophone(navigator),
      });
      bridge = sound.bridge;
      bridge.on("device_copy.save_failed", ({ reason }) => {
        if (reason === "place_taken") copyTaken();
      });
      // Both listen from here on, before the core's first message is read.
      const framePlatform = platformOfFrame(platform, {
        reset: { begin: resetRules.begin, restart },
        bridge,
        sound,
      });
      const wiring = startAppFrame(bridge, framePlatform);
      session.current = followSignIn(bridge, platform, {
        show: (next) => {
          if (isDone) return;
          if (next.at === "first") {
            isHousehold = next.setUpAs === "household";
            setSetUpAs(next.setUpAs);
          }
          setView(next);
        },
        onConnection: (name) => {
          setSignedInDevice(undefined);
          if (name === undefined) {
            setConnection("away");
            resetRules.onNoConnection();
            return;
          }
          setHouseholdName(name);
          setConnection("connected");
          setIsUpdateNeeded(false);
          core.prepareClearing();
        },
        onUpdateNeeded: () => {
          setConnection("away");
          setIsUpdateNeeded(true);
          setSignedInDevice(undefined);
          resetRules.onNoConnection();
          resetRules.onUpdateNeeded();
        },
        onSignedIn: (deviceId) => {
          setSignedInDevice(deviceId);
          resetRules.onSignedIn();
        },
        isResetUnderWay: resetRules.isNoted,
        onUnreadable: breakDown,
      });
      setOpened({ bridge, wiring, framePlatform, sound });
    }, breakDown);
    const deadline = setTimeout(
      () => setConnection((now) => (now === "connecting" ? "silent" : now)),
      START_WAIT_MS,
    );
    return () => {
      isRemoved.current = true;
      clearTimeout(deadline);
      end();
    };
  }, [core, platform, loadAnew, forgetPerson, clearAndLoadAnew, place, turn]);

  if (ended === "damaged") {
    return (
      <Damaged
        onTryAgain={loadAnew}
        onReset={async () => {
          // The note would clear what another tab has set up since.
          if (await place.has(turn)) noteReset("reset");
          await clearAndLoadAnew();
        }}
      />
    );
  }
  if (ended === "not_saved") return <NotSaved onTryAgain={loadAnew} />;
  if (ended === "not_cleared") return <NotCleared onTryAgain={loadAnew} />;

  if (ended === "broken") return <CouldNotStart onTryAgain={loadAnew} />;

  // The server has the page that fits it.
  const needsNewPage = isUpdateNeeded || connection === "silent";
  const tryAgain = () => {
    if (needsNewPage) loadAnew();
    else {
      const address = window.location.host;
      opened?.bridge.send("session.connect", { address });
    }
  };
  const isAway = connection === "away" || connection === "silent";

  const canSet = opened !== undefined && setUpAs !== undefined;
  // Whatever home said last, a clearing stays in view until it has worked.
  if (canSet && (isClearing || (isInSettings && view.at === "first"))) {
    return (
      <SettingsPage
        bridge={opened.bridge}
        runner={opened.wiring.resetRunner}
        isHousehold={setUpAs === "household"}
        signedInDevice={signedInDevice}
        isClearing={isClearing}
        onUpdate={isUpdateNeeded ? loadAnew : undefined}
        onBack={() => setIsInSettings(false)}
      />
    );
  }

  if (view.at === "first" && view.setUpAs === "personal" && opened) {
    return (
      <PersonalApp
        wiring={opened.wiring}
        platform={opened.framePlatform}
        sound={opened.sound}
        onReachHome={needsNewPage ? loadAnew : undefined}
      />
    );
  }
  if (view.at === "first") {
    return (
      <FirstScreen
        householdName={householdName}
        connection={connection}
        isHousehold={view.setUpAs === "household"}
        onTryAgain={tryAgain}
        onOpenSettings={canSet ? () => setIsInSettings(true) : undefined}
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
  // One element for both: the set-up goes on with its last step.
  if ((view.at === "set_up" || view.at === "voice_step") && opened) {
    return (
      <SetUp
        bridge={opened.bridge}
        platform={opened.framePlatform}
        isAtVoiceStep={view.at === "voice_step"}
        isSignedIn={signedInDevice !== undefined}
        onWaiting={(registration, steps) =>
          session.current?.keepWaiting(registration, steps)
        }
        onVoiceStepOver={(isSettled) =>
          session.current?.finishVoiceStep(isSettled)
        }
      />
    );
  }
  if (connection === "silent") return <OutOfReach onTryAgain={tryAgain} />;
  return <FirstScreen connection="connecting" onTryAgain={tryAgain} />;
}

/**
 * A browser that is not set up, or only has the step for the voice left. What
 * comes before the welcome goes here, as a pane of its own in place of
 * `SetupScreen`: "Heem on the Home Screen", for Safari on an iPhone.
 */
function SetUp(props: {
  bridge: Bridge;
  platform: AppPlatform;
  isAtVoiceStep: boolean;
  isSignedIn: boolean;
  onWaiting: (registration: WaitingRegistration, steps: number) => void;
  onVoiceStepOver: (isSettled: boolean) => void;
}) {
  const isSettled = useRef(false);
  return (
    <PlatformProvider platform={props.platform}>
      <SetupScreen
        bridge={props.bridge}
        walk={false}
        onlyVoiceStep={props.isAtVoiceStep}
        signedIn={props.isSignedIn}
        onWaiting={props.onWaiting}
        // It shows only now. A page that is loaded anew comes back to it.
        onVoiceStepDone={() => {
          isSettled.current = true;
        }}
        onFinished={() => props.onVoiceStepOver(isSettled.current)}
      />
    </PlatformProvider>
  );
}
