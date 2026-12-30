import { AppFrame, type startAppFrame } from "@heem/app-frame";
import { type AppPlatform, PlatformProvider } from "@heem/app-frame/platform";
import { type MediaRelay, usePlayback } from "@heem/screens";
import { useEffect, useSyncExternalStore } from "react";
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

/** The frame of the app, in a browser that is set up as personal. */
export function PersonalApp({
  wiring,
  platform,
  sound,
  onReachHome,
}: {
  wiring: ReturnType<typeof startAppFrame>;
  platform: AppPlatform;
  sound: BrowserSound;
  /** Given while only another page can reach home. */
  onReachHome?: () => void;
}) {
  const { bridge, feed } = wiring.notificationHub;
  const { playback } = usePlayback(bridge, mediaRelay);
  const problem = useSyncExternalStore(sound.subscribe, sound.problem);
  const wakeWordProblem = useSyncExternalStore(
    sound.subscribe,
    sound.wakeWordProblem,
  );
  // From the start, not only once the settings show the switch.
  useEffect(() => platform.webAppListening?.subscribe(() => {}), [platform]);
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
        isSetUp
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
