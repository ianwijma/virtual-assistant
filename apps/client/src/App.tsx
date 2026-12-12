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
import {
  fakeListeningApi,
  fakeSettingsStore,
  previewFromUrl,
  SettingsView,
  tauriListeningApi,
} from "./settings";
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
// The listening setting: the desktop's commands, or a fake in a browser. In a
// browser `?listening=set` and the like start in a state of the design.
const listeningPreview = previewFromUrl(location.search);
const listeningApi = inMock
  ? fakeListeningApi(listeningPreview.status)
  : tauriListeningApi();
// `?settings=voice/listening` opens the Voice group.
const settingsGroupAtStart = new URLSearchParams(location.search)
  .get("settings")
  ?.split("/")[0];

/** `?view=settings` or `?view=notifications` opens that view at start. */
function startScreen(): Screen {
  const view = new URLSearchParams(location.search).get("view");
  return view === "settings" || view === "notifications" ? view : "setup";
}

/** The set-up (five panes), then the chat. `walk` goes through them by itself. */
export function App(props: { walk?: boolean }) {
  const walk = props.walk ?? false;
  const [screen, setScreen] = useState<Screen>(startScreen);
  // The screens to go back to, the last one on top.
  const before = useRef<Screen[]>([]);
  const goBack = () => setScreen(before.current.pop() ?? "setup");
  const { cards, history, setListOpen } = useNotificationCards(feed);
  const [cardListOpen, setCardListOpen] = useState(false);
  // Screens shown once stay mounted, so their state survives a visit elsewhere.
  const [reached, setReached] = useState<ReadonlySet<Screen>>(
    () => new Set([screen]),
  );
  if (!reached.has(screen)) {
    setReached(new Set([...reached, screen]));
  }

  // Mock only: deliver the samples once after start so cards show.
  useEffect(() => {
    if (!inMock || walk) return;
    const timers = [
      setTimeout(() => fakeFeed.deliver(sampleReminder), 1000),
      setTimeout(() => fakeFeed.deliver(sampleTimer), 1300),
      setTimeout(() => fakeFeed.deliver(sampleQuestion), 1600),
    ];
    return () => {
      for (const timer of timers) clearTimeout(timer);
    };
  }, [walk]);

  // Ctrl+, opens Settings; Escape in Notifications goes back (Settings
  // handles its own Escape).
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key === ",") {
        event.preventDefault();
        if (screen !== "settings") {
          before.current.push(screen);
          setScreen("settings");
        }
      } else if (
        event.key === "Escape" &&
        screen === "notifications" &&
        !cardListOpen
      ) {
        goBack();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [screen, cardListOpen]);

  const slot = (name: Screen) => (screen === name ? "contents" : "hidden");

  return (
    <>
      {reached.has("setup") && (
        <div className={slot("setup")}>
          <SetupScreen
            bridge={bridge}
            walk={walk}
            onGranted={() => setScreen("chat")}
          />
        </div>
      )}
      {reached.has("chat") && (
        <div className={slot("chat")}>
          <ChatScreen bridge={bridge} walk={walk} />
        </div>
      )}
      {reached.has("settings") && (
        <div className={slot("settings")}>
          <SettingsView
            store={settingsStore}
            listeningApi={listeningApi}
            initialListeningDraft={inMock ? listeningPreview.draft : undefined}
            initialGroupId={settingsGroupAtStart}
            active={screen === "settings" && !cardListOpen}
            onLeave={goBack}
          />
        </div>
      )}
      {reached.has("notifications") && (
        <div className={slot("notifications")}>
          <NotificationsView notifications={history} />
        </div>
      )}
      <NotificationCards
        cards={cards}
        onListOpenChange={(open) => {
          setListOpen(open);
          setCardListOpen(open);
        }}
      />
    </>
  );
}
