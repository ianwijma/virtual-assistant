import { startAppFrame } from "@heem/app-frame";
import { type AppPlatform, PlatformProvider } from "@heem/app-frame/platform";
import {
  type ApprovedRequest,
  SetupScreen,
  WaitingPane,
} from "@heem/app-frame/setup-screens";
import type { Bridge, WaitingRegistration } from "@heem/bridge";
import type {
  SavedCopyBridge,
  SavedCopyOpenFailure,
} from "@heem/bridge/saved-copy-worker";
import { OutOfReachBanner } from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { BrowserFrame } from "./BrowserFrame";
import type { CoreEvents } from "./bridge";
import {
  type BrowserPlatform,
  type FramePlatform,
  platformOfFrame,
} from "./browserPlatform";
import { capabilities } from "./browserPlatform/capabilities";
import { pendingOff } from "./browserPlatform/webAppListening";
import { FirstScreen } from "./FirstScreen";
import { noteWentBack } from "./keptPage/wentBack";
import {
  CouldNotStart,
  Damaged,
  FinishSetUp,
  NotApproved,
  NotCleared,
  NotSaved,
  OutOfReach,
} from "./messages";
import { clearBrowser, isResetNoted, noteReset } from "./reset/clearBrowser";
import { createResetRules } from "./reset/resetRules";
import { createTimerRinging, type TimerRinging } from "./ringing/timerRinging";
import { SettingsPage } from "./SettingsPage";
import {
  followSignIn,
  type RequestToJoin,
  type Session,
  type SetUpAs,
  type View,
} from "./session";
import { type BrowserSound, createBrowserSound } from "./sound/browserSound";
import { keepsMicrophone } from "./sound/keepsMicrophone";
import { createRingPlayer } from "./sound/ringPlayer";
import { openRingSpeaker } from "./sound/ringSpeaker";
import { browserSoundDevices } from "./sound/soundDevices";
import type { TabPlace } from "./tabPlace";

/** How long the first welcome may take, as in the admin panel. */
export const START_WAIT_MS = 15_000;

/** These show only once the server's own first set-up is finished. */
const KEEPS_PAGE: readonly View["at"][] = [
  "set_up",
  "waiting",
  "voice_step",
  "first",
];

/** How far this page is with its server. */
type Connection =
  | "connecting"
  | "connected"
  /** Lost, or not made. The core tries again by itself. */
  | "away"
  /** The server takes the connection and says nothing. */
  | "silent";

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
  const { loadAnew, keptPage, forgetPerson, systemNotifications } = platform;
  const [connection, setConnection] = useState<Connection>("connecting");
  const [view, setView] = useState<View>({ at: "starting" });
  const [isUpdateNeeded, setIsUpdateNeeded] = useState(false);
  // Home answered the last attempt, on an older version than this page.
  const [isHomeOlder, setIsHomeOlder] = useState(false);
  // The same, while nothing is set up here: the page can go back to home's.
  const [isOlderForNobody, setIsOlderForNobody] = useState(false);
  const [ended, setEnded] = useState<Ended>();
  // `wiring`: what the frame keeps on this core. It holds the one reset runner.
  const [opened, setOpened] = useState<{
    bridge: Bridge;
    wiring: ReturnType<typeof startAppFrame>;
    framePlatform: FramePlatform;
    sound: BrowserSound;
    ringing: TimerRinging;
  }>();
  // Set while home has this browser signed in on the open connection.
  const [isSignedIn, setIsSignedIn] = useState(false);
  // As the frame last had it, for a clearing that outlives the frame.
  const [setUpAs, setSetUpAs] = useState<SetUpAs>();
  // The core is closed for a reset or a sign-out.
  const [isClearing, setIsClearing] = useState(false);
  const session = useRef<Session>(undefined);
  const isRemoved = useRef(false);
  /** "Try again" was pressed: the answer to this attempt may take the page back. */
  const notePress = useRef(() => {});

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
    let ringing: TimerRinging | undefined;
    // Home said last that it is older, and nothing is set up here.
    let mayGoBack = false;
    // The next answer is to an attempt that a person asked for, or this one was.
    let isPressed = false;
    let wasPressed = false;
    notePress.current = () => {
      isPressed = true;
    };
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
      // Before the bridge: the core hears that nothing rings here any more.
      ringing?.close();
      // Before it too, so that the microphone's way to the core ends while it is
      // there.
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
    /**
     * Nothing is set up here and home is older: go back to home's page. Its core
     * cannot open a copy of a newer one, so that goes too.
     */
    const goBack = async (how: "by_itself" | "at_a_press") => {
      const isByItself = how === "by_itself";
      // Without a lock another tab may have set this browser up, and this one would
      // not know: then only a press does it.
      const hasPlace = isByItself ? place.holdsLock(turn) : place.has(turn);
      if (!(await hasPlace) || !mayGoBack || isDone) return;
      // A reset goes first. The page after it finishes that, and comes here again.
      if (resetRules.isNoted() || isResetNoted()) {
        if (!isByItself) loadAnew();
        return;
      }
      if (isByItself && !noteWentBack()) return;
      end();
      let isCleared = true;
      try {
        await clearBrowser(core.clearCopy, forgetPerson);
      } catch (error) {
        console.warn("web app: the empty copy is not cleared", error);
        isCleared = false;
      }
      // Also when it is not cleared: home's page has a way out of its own.
      await keptPage.forget();
      if (isCleared) {
        if (!isRemoved.current) loadAnew();
        return;
      }
      place.free(turn);
      setEnded("not_cleared");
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
          // The copy is cleared, with the choice that this one goes before.
          pendingOff.keep(undefined);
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
      const placeOfTurn = {
        isSure: () => place.isSure(turn),
        has: () => place.has(turn),
        isHere: () => {
          const now = place.get();
          return now.at === "here" && now.turn === turn;
        },
        subscribe: place.subscribe,
      };
      const ringPlayer = createRingPlayer({
        openSpeaker: openRingSpeaker,
        page: document,
        place: placeOfTurn,
      });
      // Its bridge is the one for everything from here on: it has to see each
      // message of a call. Outside a call it does nothing.
      sound = createBrowserSound({
        bridge: openedBridge,
        core: openedBridge.sound,
        devices: browserSoundDevices,
        page: document,
        place: placeOfTurn,
        capabilities,
        ringPlayer,
        keepsMicrophone: keepsMicrophone(navigator),
      });
      const { bridge: bridgeOfSound } = sound;
      bridge = {
        ...bridgeOfSound,
        send: (type, body, options) => {
          // "Try again" in the app: home may answer, and have a newer page.
          if (type === "session.retry") void keptPage.lookForNewer();
          return bridgeOfSound.send(type, body, options);
        },
      };
      bridge.on("device_copy.save_failed", ({ reason }) => {
        if (reason === "place_taken") copyTaken();
      });
      // Both listen from here on, before the core's first message is read.
      const framePlatform = platformOfFrame(platform, {
        reset: {
          begin: async (...asked) => {
            await resetRules.begin(...asked);
            // Nothing of who is leaving rings, also while the reset still runs.
            ringing?.follow(undefined);
          },
          restart,
        },
        bridge,
        sound,
      });
      const wiring = startAppFrame(bridge, framePlatform);
      ringing = createTimerRinging({
        bridge,
        feed: wiring.notificationHub.feed,
        player: ringPlayer,
        page: document,
        place: placeOfTurn,
        systemNotifications,
      });
      session.current = followSignIn(bridge, platform, {
        show: (next) => {
          if (isDone) return;
          if (next.at === "first") {
            isHousehold = next.setUpAs === "household";
            setSetUpAs(next.setUpAs);
          }
          // Once that is finished, home sends the page on to the household's
          // address. A page that is kept at this one would never ask it.
          if (next.at === "finish_set_up") void keptPage.forget();
          else if (KEEPS_PAGE.includes(next.at)) keptPage.keep();
          // It rings only where it can show: not after home removed this browser.
          const isLeaving = next.at !== "first" || resetRules.isNoted();
          ringing?.follow(isLeaving ? undefined : next.setUpAs);
          setView(next);
        },
        onOlderHomeForNobody: () => {
          mayGoBack = true;
          setIsOlderForNobody(true);
          void goBack(wasPressed ? "at_a_press" : "by_itself");
        },
        onConnection: (isReached, failure) => {
          mayGoBack = false;
          wasPressed = isPressed;
          isPressed = false;
          setIsOlderForNobody(false);
          setIsSignedIn(false);
          const isOlder = failure === "older_server";
          setIsHomeOlder(isOlder);
          if (!isReached) {
            setConnection("away");
            // This attempt never got to home's version, or home is the older one
            // now. A lost connection comes right after home said it: that stays.
            if (failure) setIsUpdateNeeded(false);
            resetRules.onNoConnection(failure);
            return;
          }
          setConnection("connected");
          setIsUpdateNeeded(false);
          core.prepareClearing();
          void keptPage.lookForNewer();
        },
        onUpdateNeeded: () => {
          setConnection("away");
          setIsHomeOlder(false);
          setIsUpdateNeeded(true);
          setIsSignedIn(false);
          resetRules.onNoConnection();
          resetRules.onUpdateNeeded();
        },
        onSignedIn: () => {
          setIsSignedIn(true);
          resetRules.onSignedIn();
        },
        isResetUnderWay: resetRules.isNoted,
        onUnreadable: breakDown,
      });
      setOpened({ bridge, wiring, framePlatform, sound, ringing });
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
  }, [
    core,
    platform,
    loadAnew,
    keptPage,
    forgetPerson,
    systemNotifications,
    clearAndLoadAnew,
    place,
    turn,
  ]);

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

  // The server has the page that fits it. A plain reload gives the kept one.
  const loadNewest = () => void keptPage.loadNewest();
  if (ended === "broken") {
    return (
      <CouldNotStart
        onTryAgain={() => void keptPage.loadNewest({ isBroken: true })}
      />
    );
  }

  const needsNewPage = isUpdateNeeded || connection === "silent";
  const tryAgain = () => {
    if (needsNewPage) loadNewest();
    else {
      notePress.current();
      const address = window.location.host;
      opened?.bridge.send("session.connect", { address });
      void keptPage.lookForNewer();
    }
  };
  const isAway = connection === "away" || connection === "silent";

  // Whatever home said last, a clearing stays in view until it has worked.
  if (isClearing && opened && setUpAs) {
    return (
      <SettingsPage
        runner={opened.wiring.resetRunner}
        isHousehold={setUpAs === "household"}
      />
    );
  }

  if (view.at === "first" && view.setUpAs && opened) {
    return (
      <BrowserFrame
        setUpAs={view.setUpAs}
        wiring={opened.wiring}
        platform={opened.framePlatform}
        sound={opened.sound}
        ringing={opened.ringing}
        keptPage={keptPage}
        needsNewPage={needsNewPage}
        isOtherVersion={isUpdateNeeded || isHomeOlder}
      />
    );
  }
  // Only home can take the request of a household device back.
  const startOverOf = (request: RequestToJoin) =>
    connection === "connected" && request.isAnnounced
      ? () => session.current?.startOver()
      : undefined;
  const withdrawalProblemOf = (request: RequestToJoin) =>
    request.isWithdrawalLost && !isAway
      ? "Home did not answer. Try again."
      : undefined;
  if (view.at === "waiting") {
    return (
      <WaitingPane
        // The last one is of the pane with the name.
        step={view.steps - 2}
        steps={view.steps}
        matchNumber={view.matchNumber}
        notice={
          isAway ? (
            <OutOfReachBanner isHomeOlder={isHomeOlder} onTryAgain={tryAgain} />
          ) : undefined
        }
        problem={withdrawalProblemOf(view)}
        onStartOver={startOverOf(view)}
      />
    );
  }
  // A set-up on a page that does not fit the server cannot go on.
  if (
    view.at === "out_of_reach" ||
    isOlderForNobody ||
    (view.at === "set_up" && isUpdateNeeded)
  ) {
    return <OutOfReach onTryAgain={tryAgain} />;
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
    const request = view.at === "set_up" ? view.approved : undefined;
    return (
      <SetUp
        approved={
          request && {
            waitingToken: request.waitingToken,
            steps: request.steps,
            onStartOver: startOverOf(request),
            problem: withdrawalProblemOf(request),
          }
        }
        bridge={opened.bridge}
        platform={opened.framePlatform}
        isAtVoiceStep={view.at === "voice_step"}
        isSignedIn={isSignedIn}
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
  return <FirstScreen />;
}

/**
 * A browser that is not set up, or only has the step for the voice left. What
 * comes before the welcome goes here, as a pane of its own in place of
 * `SetupScreen`: "Heem on the Home Screen", for Safari on an iPhone.
 */
function SetUp(props: {
  bridge: Bridge;
  platform: AppPlatform;
  approved: ApprovedRequest | undefined;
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
        approved={props.approved}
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
