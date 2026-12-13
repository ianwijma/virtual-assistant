import { useEffect, useRef, useState } from "react";
import { openBridge } from "./bridge";
import { watchAssignedAssistant } from "./chat/conversation";
import { devNotificationFeed } from "./devFeed";
import {
  LauncherView,
  memoryLauncherUsage,
  tauriLauncherUsage,
} from "./launcher";
import { createNotificationHub } from "./notificationHub";
import { NotificationCards, useNotificationCards } from "./notifications";
import { DesktopScreens } from "./screens";
import { usePeople } from "./screens/usePeople";
import { useSession } from "./screens/useSession";
import {
  bridgeSettingsStore,
  fakeListeningApi,
  previewFromUrl,
  SettingsView,
  tauriListeningApi,
} from "./settings";
import { SetupScreen } from "./setup/SetupScreen";

type Screen = "setup" | "main" | "settings" | "launcher";

// One bridge for the whole run of the app.
const bridge = openBridge();
// The server names the assistants right after the grant, before the main
// screens exist, so listen from the start.
watchAssignedAssistant(bridge);

// No Tauri around: a browser with the mock.
const inMock = !("__TAURI_INTERNALS__" in window);
// One subscription to the notification messages feeds the card shelf and the
// Overview list, so a notification sent before the screens mount reaches both.
const notificationHub = createNotificationHub(bridge);
// The fake feed is for a development build in a browser; the app and a
// release build read the bridge.
const feed =
  import.meta.env.DEV && inMock ? devNotificationFeed() : notificationHub.feed;
// How often each launcher action is run: kept by the desktop, or in memory in a browser.
const launcherUsage = inMock ? memoryLauncherUsage() : tauriLauncherUsage();
// The listening setting: the desktop's commands, or a fake in a browser. In a
// browser `?listening=set` and the like start in a state of the design.
const listeningPreview = previewFromUrl(location.search);
const listeningApi =
  import.meta.env.DEV && inMock
    ? fakeListeningApi(listeningPreview.status)
    : tauriListeningApi();
// `?settings=voice/listening` opens the Voice group.
const settingsGroupAtStart = new URLSearchParams(location.search)
  .get("settings")
  ?.split("/")[0];

// This device's id, from the server's welcome, or from the grant that registers
// it: the welcome before sign-in has none, and the grant is the one message
// that comes with the id when set-up ends.
const deviceOwner = new Promise<{ type: "device"; device: string }>(
  (resolve) => {
    const stopWelcome = bridge.on("session.welcome", (body) => {
      if (!body.device) return;
      stopWelcome();
      stopGranted();
      resolve({ type: "device", device: body.device });
    });
    const stopGranted = bridge.on("signin.granted", (body) => {
      stopWelcome();
      stopIdentity();
      stopGranted();
      resolve({ type: "device", device: body.device });
    });
    // Offline at start there is no welcome: the identity the device kept
    // names it until a live welcome or grant does.
    const stopIdentity = bridge.on("device_copy.identity", (body) => {
      if (!body.device_id) return;
      stopWelcome();
      stopIdentity();
      stopGranted();
      resolve({ type: "device", device: body.device_id });
    });
  },
);
bridge.send("device_copy.identity_read", {});

// The store of this device's settings: it reads and saves once the id is known.
const settingsStore = bridgeSettingsStore(bridge, deviceOwner);

/** `?view=settings` or `?view=launcher` opens that screen at start. */
function startScreen(): Screen {
  const view = new URLSearchParams(location.search).get("view");
  return view === "settings" || view === "launcher" ? view : "setup";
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

  // The launcher: a view of this window, opened by the desktop's global key
  // (the `launcher-open` event) and, in a browser, by `?view=launcher`.
  const screenNow = useRef(screen);
  screenNow.current = screen;
  const [areaRequest, setAreaRequest] = useState<{ key: string; at: number }>();
  const session = useSession(notificationHub.bridge);
  const people = usePeople(notificationHub.bridge, session.personId ?? "");
  const me = people.find((entry) => entry.personId === session.personId);
  useEffect(() => {
    if (inMock) return;
    let stopped = false;
    let stop: (() => void) | undefined;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen("launcher-open", () => {
          // Before the set-up ends there is no launcher.
          const current = screenNow.current;
          if (current === "setup" || current === "launcher") return;
          before.current.push(current);
          setScreen("launcher");
        }),
      )
      .then((unlisten) => {
        if (stopped) unlisten();
        else stop = unlisten;
      });
    return () => {
      stopped = true;
      stop?.();
    };
  }, []);
  const openAreaFromLauncher = (key: string) => {
    // The launcher took the place of the screen before it: drop that step.
    before.current.pop();
    setAreaRequest({ key, at: Date.now() });
    setScreen("main");
  };

  // A device with a kept sign-in opens the main screens: on an authenticated
  // welcome (a kept credential resumed), and, offline, on the page location
  // the core replays at start. Only the set-up is left; a visit to Settings
  // stays. An unpaired device keeps the set-up.
  useEffect(() => {
    const toMain = () =>
      setScreen((current) => (current === "setup" ? "main" : current));
    const stops = [
      bridge.on("session.welcome", (body) => {
        if (body.device) toMain();
      }),
      bridge.on("session.page_location", (body) => {
        if (body.location === "main") toMain();
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, []);

  // The main screens are where a restart returns to: tell the core, which
  // keeps it with the sign-in and forgets it with the sign-in.
  useEffect(() => {
    if (screen === "main")
      bridge.send("session.page_location", { location: "main" });
  }, [screen]);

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
          <DesktopScreens
            bridge={notificationHub.bridge}
            onOpenSettings={openSettings}
            areaRequest={areaRequest}
          />
        </div>
      )}
      {reached.has("launcher") && (
        <div className={slot("launcher")}>
          <LauncherView
            bridge={notificationHub.bridge}
            usage={launcherUsage}
            active={screen === "launcher" && !cardListOpen}
            assistantName={session.assistantName ?? "Assistant"}
            personName={me?.name ?? ""}
            personAccent={
              typeof me?.accent === "string" ? me.accent : undefined
            }
            onOpenArea={openAreaFromLauncher}
            onOpenSettings={openSettings}
            onClose={goBack}
          />
        </div>
      )}
      {reached.has("settings") && (
        <div className={slot("settings")}>
          <SettingsView
            store={settingsStore}
            listeningApi={listeningApi}
            initialListeningDraft={
              import.meta.env.DEV && inMock ? listeningPreview.draft : undefined
            }
            initialGroupId={settingsGroupAtStart}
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
