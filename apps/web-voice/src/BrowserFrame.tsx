import { AppFrame, type startAppFrame } from "@heem/app-frame";
import { type AppPlatform, PlatformProvider } from "@heem/app-frame/platform";
import { type MediaRelay, usePlayback } from "@heem/screens";
import { useEffect, useSyncExternalStore } from "react";
import { forgetAddress } from "./browserPlatform/pageAddresses";
import { createScreenLock } from "./screenLock";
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

/**
 * The frame of the app, in a browser that is set up: the pages of a person, or
 * the screens of the household tablet.
 */
export function BrowserFrame({
  setUpAs,
  wiring,
  platform,
  sound,
  onReachHome,
  isPageOutdated,
}: {
  setUpAs: SetUpAs;
  wiring: ReturnType<typeof startAppFrame>;
  platform: AppPlatform;
  sound: BrowserSound;
  /** Given while only another page can reach home. */
  onReachHome?: () => void;
  /** This page and the server are of versions that do not work together. */
  isPageOutdated: boolean;
}) {
  const { bridge, feed } = wiring.notificationHub;
  const { playback } = usePlayback(bridge, mediaRelay);
  const problem = useSyncExternalStore(sound.subscribe, sound.problem);
  const wakeWordProblem = useSyncExternalStore(
    sound.subscribe,
    sound.wakeWordProblem,
  );
  useEffect(() => {
    // From the start, not only once the settings show the switch. Only a
    // personal page has it.
    if (setUpAs === "personal") {
      return platform.webAppListening?.subscribe(() => {});
    }
    // The address may still name a page of a person.
    forgetAddress();
    return createScreenLock(document, navigator.wakeLock).close;
  }, [setUpAs, platform]);
  const noticeOf = (what: typeof problem | typeof wakeWordProblem) =>
    what && (
      <SoundNotice
        problem={what}
        onTryAgain={sound.tryAgain}
        onShowCertificate={() => platform.openCertificatePage?.()}
      />
    );
  return (
    <PlatformProvider platform={platform}>
      <AppFrame
        setUpAs={setUpAs}
        isPageOutdated={isPageOutdated}
        wiring={wiring}
        feed={feed}
        playback={playback}
        onCard={onCard}
        onReachHome={onReachHome}
        callNotice={noticeOf(problem)}
        wakeWordNotice={noticeOf(wakeWordProblem)}
        listeningNow={
          problem && problem !== "no_sound" ? noMicrophone : undefined
        }
      />
    </PlatformProvider>
  );
}
