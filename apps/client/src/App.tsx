import { useEffect, useRef, useState } from "react";
import { openBridge } from "./bridge";
import { watchAssignedAssistant } from "./chat/conversation";
import { devNotificationFeed } from "./devFeed";
import {
  bridgeNotificationFeed,
  NotificationCards,
  useNotificationCards,
} from "./notifications";
import { DesktopScreens } from "./screens";
import {
  bridgeSettingsStore,
  type SettingsStore,
  SettingsView,
} from "./settings";
import { SetupScreen } from "./setup/SetupScreen";

type Screen = "setup" | "main" | "settings";

// One bridge for the whole run of the app.
const bridge = openBridge();
// The server names the assistants right after the grant, before the main
// screens exist, so listen from the start.
watchAssignedAssistant(bridge);

// The fake feed is for a development build in a browser; the app and a
// release build read the bridge.
const feed =
  import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)
    ? devNotificationFeed()
    : bridgeNotificationFeed(bridge);

// This device's id, from the server's welcome, or from the grant that registers
// it: the welcome before sign-in has none, and the grant is the one message
// that comes with the id when set-up ends.
let deviceId: string | undefined;
bridge.on("session.welcome", (body) => {
  deviceId = body.device ?? deviceId;
});
bridge.on("signin.granted", (body) => {
  deviceId = body.device;
});

// The store of this device's settings, made on first use after the welcome.
// Before the welcome nothing is read and nothing is sent.
function deviceSettingsStore(): SettingsStore {
  let store: SettingsStore | undefined;
  const real = () => {
    if (deviceId)
      store ??= bridgeSettingsStore(bridge, {
        type: "device",
        device: deviceId,
      });
    return store;
  };
  return {
    load: async () => (await real()?.load()) ?? [],
    save: async (changes) =>
      (await real()?.save(changes)) ?? {
        applied: [],
        refused: [],
        denied: [],
        unsent: changes.map((change) => change.change),
      },
  };
}
const settingsStore = deviceSettingsStore();

/** `?view=settings` opens the settings at start. */
function startScreen(): Screen {
  const view = new URLSearchParams(location.search).get("view");
  return view === "settings" ? view : "setup";
}

/** The set-up (five panes), then the shared screens. `walk` goes through the set-up by itself. */
export function App(props: { walk?: boolean }) {
  const walk = props.walk ?? false;
  const [screen, setScreen] = useState<Screen>(startScreen);
  // The screens to go back to, the last one on top.
  const before = useRef<Screen[]>([]);
  const goBack = () => setScreen(before.current.pop() ?? "setup");
  const { cards, setListOpen } = useNotificationCards(feed);
  const [cardListOpen, setCardListOpen] = useState(false);
  // Screens shown once stay mounted, so their state survives a visit elsewhere.
  // The shared screens mount from the start (hidden): they listen for the
  // session's welcome, which comes before the set-up ends.
  const [reached, setReached] = useState<ReadonlySet<Screen>>(
    () => new Set([screen, "main"]),
  );
  if (!reached.has(screen)) {
    setReached(new Set([...reached, screen]));
  }

  const openSettings = () => {
    if (screen === "settings") return;
    before.current.push(screen);
    setScreen("settings");
  };

  // Ctrl+, opens Settings (Settings handles its own Escape).
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key === ",") {
        event.preventDefault();
        openSettings();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const slot = (name: Screen) => (screen === name ? "contents" : "hidden");

  return (
    <>
      {reached.has("setup") && (
        <div className={slot("setup")}>
          <SetupScreen
            bridge={bridge}
            walk={walk}
            onGranted={() => setScreen("main")}
          />
        </div>
      )}
      {reached.has("main") && (
        <div className={slot("main")}>
          <DesktopScreens bridge={bridge} onOpenSettings={openSettings} />
        </div>
      )}
      {reached.has("settings") && (
        <div className={slot("settings")}>
          <SettingsView
            store={settingsStore}
            active={screen === "settings" && !cardListOpen}
            onLeave={goBack}
          />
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
