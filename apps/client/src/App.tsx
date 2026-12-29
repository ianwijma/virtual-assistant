import { AppFrame, startAppFrame } from "./AppFrame";
import {
  assistantApart,
  openAssistantWindow,
} from "./assistantWindow/assistantWindow";
import { openBridge } from "./bridge";
import { windowPeer } from "./chat/windowPeer";
import { devNotificationFeed } from "./devFeed";
import { areasInLauncher } from "./launcher/launcherHost";
import { useWindowPlayback } from "./media/useWindowPlayback";
import type { NotificationFeed } from "./notifications";
import { previewFromUrl } from "./settings";
import { platform } from "./tauriPlatform";
import { cardsApart } from "./tauriPlatform/cards";

// One bridge for the whole run of the app. What the page listens for from the
// start is set up right after it.
const wiring = startAppFrame(openBridge(), platform);
const { notificationHub } = wiring;

// No Tauri around: a browser with the mock.
const inMock = !("__TAURI_INTERNALS__" in window);

// The feed of the cards this page draws. On a personal desktop the cards have a
// window of their own (CardsRoot), so there are none here. The fake feed is for
// a development build in a browser.
const noFeed: NotificationFeed = {
  onDelivered: () => () => {},
  onChanged: () => () => {},
  onRemoved: () => () => {},
  onConfirmed: () => () => {},
  onConnected: () => () => {},
  sendReceived: () => {},
};
const pageFeed =
  import.meta.env.DEV && inMock ? devNotificationFeed() : notificationHub.feed;
const feed = cardsApart ? noFeed : pageFeed;

// The assistant's own window, on a person's computer.
const assistantWindow = assistantApart
  ? { open: openAssistantWindow, peer: windowPeer("mirror") }
  : undefined;

/** The main window of the installed app: the shared frame on Tauri. */
export function App(props: { walk?: boolean }) {
  // Above every page, so that music goes on in Settings too.
  const { playback, onCard } = useWindowPlayback(
    notificationHub.bridge,
    areasInLauncher ? "settings" : "main",
  );
  return (
    <AppFrame
      walk={props.walk}
      wiring={wiring}
      feed={feed}
      playback={playback}
      onCard={onCard}
      assistantWindow={assistantWindow}
      initialListeningDraft={
        import.meta.env.DEV && inMock
          ? previewFromUrl(location.search).draft
          : undefined
      }
    />
  );
}
