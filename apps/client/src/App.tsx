import { useEffect, useRef, useState } from "react";
import { openBridge } from "./bridge";
import { ChatScreen } from "./chat/ChatScreen";
import { watchAssignedAssistant } from "./chat/conversation";
import {
  bridgeNotificationFeed,
  fakeNotificationFeed,
  NotificationCards,
  NotificationsView,
  sampleQuestion,
  sampleReminder,
  sampleTimer,
  useNotificationCards,
} from "./notifications";
import { fakeSettingsStore, SettingsView } from "./settings";
import { SetupScreen } from "./setup/SetupScreen";

type Screen = "setup" | "chat" | "settings" | "notifications";

// One bridge for the whole run of the app.
const bridge = openBridge();
// The server names the assistants right after the grant, before the chat
// screen exists, so listen from the start.
watchAssignedAssistant(bridge);

// The same test as bridge.ts: no Tauri around, so a browser with the mock.
const inMock = !("__TAURI_INTERNALS__" in window);
const fakeFeed = fakeNotificationFeed();
const feed = inMock ? fakeFeed : bridgeNotificationFeed(bridge);
// No settings message in the bridge yet, so the store is in memory.
const settingsStore = fakeSettingsStore();

if (inMock) {
  // Mock only: deliver the samples once after start so cards show.
  setTimeout(() => fakeFeed.deliver(sampleReminder), 1000);
  setTimeout(() => fakeFeed.deliver(sampleTimer), 1300);
  setTimeout(() => fakeFeed.deliver(sampleQuestion), 1600);
}

/** `?view=settings` or `?view=notifications` opens that view at start. */
function startScreen(): Screen {
  const view = new URLSearchParams(location.search).get("view");
  return view === "settings" || view === "notifications" ? view : "setup";
}

/** The set-up (five panes), then the chat. `walk` goes through them by itself. */
export function App(props: { walk?: boolean }) {
  const walk = props.walk ?? false;
  const [screen, setScreen] = useState<Screen>(startScreen);
  const before = useRef<Screen>("setup");
  const { cards, history, setListOpen } = useNotificationCards(feed);

  // Ctrl+, opens Settings; Escape in Settings or Notifications goes back.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key === ",") {
        event.preventDefault();
        if (screen !== "settings") {
          before.current = screen;
          setScreen("settings");
        }
      } else if (
        event.key === "Escape" &&
        (screen === "settings" || screen === "notifications")
      ) {
        setScreen(before.current);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [screen]);

  return (
    <>
      {screen === "setup" ? (
        <SetupScreen
          bridge={bridge}
          walk={walk}
          onGranted={() => setScreen("chat")}
        />
      ) : screen === "chat" ? (
        <ChatScreen bridge={bridge} walk={walk} />
      ) : screen === "settings" ? (
        // The launcher's close prompt will use onUnsavedChanges.
        <SettingsView store={settingsStore} />
      ) : (
        <NotificationsView notifications={history} />
      )}
      <NotificationCards cards={cards} onListOpenChange={setListOpen} />
    </>
  );
}
