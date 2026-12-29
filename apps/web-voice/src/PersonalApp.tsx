import { AppFrame, type startAppFrame } from "@heem/app-frame";
import { type AppPlatform, PlatformProvider } from "@heem/app-frame/platform";
import { type MediaRelay, usePlayback } from "@heem/screens";

const noRelay = async (): Promise<string> => {
  throw new Error("the web app cannot play media yet");
};

/** There is no sound yet: a player that is asked to play says that it cannot. */
const mediaRelay: MediaRelay = {
  mediaAddress: noRelay,
  youtubeAddress: noRelay,
};

/** So the music of a card that arrives does not start by itself. */
const onCard = () => {};

/** The frame of the app, in a browser that is set up as personal. */
export function PersonalApp({
  wiring,
  platform,
  onReachHome,
}: {
  wiring: ReturnType<typeof startAppFrame>;
  platform: AppPlatform;
  /** Given while only another page can reach home. */
  onReachHome?: () => void;
}) {
  const { bridge, feed } = wiring.notificationHub;
  const { playback } = usePlayback(bridge, mediaRelay);
  return (
    <PlatformProvider platform={platform}>
      <AppFrame
        isSetUp
        wiring={wiring}
        feed={feed}
        playback={playback}
        onCard={onCard}
        onReachHome={onReachHome}
      />
    </PlatformProvider>
  );
}
