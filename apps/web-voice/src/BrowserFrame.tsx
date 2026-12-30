import { AppFrame, type PageLeave, type startAppFrame } from "@heem/app-frame";
import { PlatformProvider } from "@heem/app-frame/platform";
import { type MediaRelay, usePlayback } from "@heem/screens";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import {
  browserFullScreen,
  type FramePlatform,
  screenNoticeAnswer,
} from "./browserPlatform";
import { forgetAddress } from "./browserPlatform/pageAddresses";
import type { KeptPage } from "./keptPage/keptPage";
import { usePageNotices } from "./keptPage/PageNotice";
import { RingNotice, TimerRings } from "./ringing/TimerRings";
import { type TimerRinging, withoutRings } from "./ringing/timerRinging";
import { ScreenNotice } from "./ScreenNotice";
import { createScreenLock, type ScreenLock } from "./screenLock";
import type { SetUpAs } from "./session";
import type { BrowserSound } from "./sound/browserSound";
import { SoundNotice } from "./sound/SoundNotice";

const noRelay = async (): Promise<string> => {
  throw new Error("the web app cannot play media yet");
};

/** Media has no sound yet: a player that is asked to play says that it cannot. */
const mediaRelay: MediaRelay = {
  mediaAddress: noRelay,
  youtubeAddress: noRelay,
};

/** So the music of a card that arrives does not start by itself. */
const onCard = () => {};

/** So the call does not say that it listens beside a microphone that fails. */
const noMicrophone = { microphoneMissing: true, speakerMissing: false };

const subscribeNothing = () => () => {};

/**
 * Keeps the screen on for as long as `isWanted`. True while the browser does not,
 * until somebody says "OK" to that.
 */
function useScreenKeptOn(isWanted: boolean) {
  const [lock, setLock] = useState<ScreenLock>();
  useEffect(() => {
    if (!isWanted) return;
    const made = createScreenLock(document, navigator.wakeLock);
    setLock(made);
    return () => {
      made.close();
      setLock(undefined);
    };
  }, [isWanted]);
  const state = useSyncExternalStore(lock?.subscribe ?? subscribeNothing, () =>
    lock?.state(),
  );
  const [isTold, setIsTold] = useState(
    () => screenNoticeAnswer.read() === "ok",
  );
  const acknowledge = useCallback(() => {
    screenNoticeAnswer.keep("ok");
    setIsTold(true);
  }, []);
  const mayTurnOff = state === "refused" || state === "unsupported";
  return { isToTell: mayTurnOff && !isTold, acknowledge };
}

/**
 * The frame of the app, in a browser that is set up: the pages of a person, or
 * the screens of the household tablet.
 */
export function BrowserFrame({
  setUpAs,
  wiring,
  platform,
  sound,
  ringing,
  keptPage,
  needsNewPage,
  isOtherVersion,
}: {
  setUpAs: SetUpAs;
  wiring: ReturnType<typeof startAppFrame>;
  platform: FramePlatform;
  sound: BrowserSound;
  ringing: TimerRinging;
  keptPage: KeptPage;
  /** Only another page can reach home: "Try again" loads the newest, as Load does. */
  needsNewPage: boolean;
  /** This page and the server are of versions that do not work together. */
  isOtherVersion: boolean;
}) {
  const { bridge, feed } = wiring.notificationHub;
  // A ring for this page has its own card and sound.
  const feedOfCards = useMemo(() => withoutRings(feed), [feed]);
  const { rings, needsTouchFirst } = useSyncExternalStore(
    ringing.subscribe,
    ringing.get,
  );
  const { webAppListening } = platform;
  const isHousehold = setUpAs === "household";
  const { playback } = usePlayback(bridge, mediaRelay);
  const problem = useSyncExternalStore(sound.subscribe, sound.problem);
  const wakeWordProblem = useSyncExternalStore(
    sound.subscribe,
    sound.wakeWordProblem,
  );
  // From the start, not only once the settings show the switch.
  const isListeningUnread = useSyncExternalStore(
    webAppListening.subscribe,
    webAppListening.isUnread,
  );
  const screen = useScreenKeptOn(isHousehold);
  const pageLeave = useRef<PageLeave>(null);
  const page = usePageNotices(bridge, keptPage, sound, pageLeave);
  useEffect(() => {
    if (!isHousehold) return;
    // The address may still name a page of a person.
    forgetAddress();
    return browserFullScreen.followFirstTouch();
  }, [isHousehold]);
  const noticeOf = (
    what: typeof problem | typeof wakeWordProblem,
    onTryAgain = sound.tryAgain,
  ) =>
    what && (
      <SoundNotice
        problem={what}
        onTryAgain={onTryAgain}
        onShowCertificate={() => platform.openCertificatePage?.()}
      />
    );
  return (
    <PlatformProvider platform={platform}>
      <AppFrame
        setUpAs={setUpAs}
        isOtherVersion={isOtherVersion}
        opensWithoutHome={page.opensWithoutHome}
        wiring={wiring}
        feed={feedOfCards}
        playback={playback}
        onCard={onCard}
        onReachHome={needsNewPage ? page.askAndLoad : undefined}
        callNotice={noticeOf(problem)}
        wakeWordNotice={
          // No page is deaf without a word: somebody may have switched it on.
          isListeningUnread
            ? noticeOf("needs_touch", webAppListening.readAtTouch)
            : noticeOf(wakeWordProblem)
        }
        ringNotice={
          // The bar of a call may wait for the same touch.
          needsTouchFirst && !problem ? (
            <RingNotice onTurnOn={ringing.turnOnSound} />
          ) : undefined
        }
        idleNotice={
          screen.isToTell ? (
            <ScreenNotice onOk={screen.acknowledge} />
          ) : undefined
        }
        pageLeave={pageLeave}
        newerPageNotice={page.newerPageNotice}
        readyNotice={page.readyNotice}
        listeningNow={
          problem && problem !== "no_sound" ? noMicrophone : undefined
        }
      />
      <TimerRings rings={rings} isHousehold={isHousehold} answers={ringing} />
    </PlatformProvider>
  );
}
