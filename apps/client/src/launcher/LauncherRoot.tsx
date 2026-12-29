import {
  createNotificationHub,
  usePeople,
  useSession,
  useShownAccent,
  useShownAssistant,
} from "@heem/app-frame/launcher";
import {
  useAppUpdate,
  useCommandKeysStatus,
  useMicrophoneMute,
  workingKeys,
} from "@heem/app-frame/settings";
import { useCallback, useEffect, useRef, useState } from "react";
import { openBridge } from "../bridge";
import { type DeviceWiring, wireDevice } from "./deviceWiring";
import { LauncherArea } from "./LauncherArea";
import { LauncherView } from "./LauncherView";
import {
  type LauncherHost,
  memoryLauncherHost,
  onLauncherCommand,
  tauriLauncherHost,
} from "./launcherHost";
import { type LauncherLayout, layoutSizes } from "./layoutSizes";
import {
  type LauncherUsage,
  memoryLauncherUsage,
  tauriLauncherUsage,
} from "./usage";

const inTauri = "__TAURI_INTERNALS__" in window;

type Wiring = {
  hub: ReturnType<typeof createNotificationHub>;
  usage: LauncherUsage;
  host: LauncherHost;
  device: DeviceWiring;
};

// The launcher page has a bridge of its own: the desktop serves every page
// that asked, and this page's ids start in a range of their own.
function wire(): Wiring {
  const hub = createNotificationHub(openBridge(), {
    appSendsReceipts: inTauri,
  });
  return {
    hub,
    usage: inTauri ? tauriLauncherUsage() : memoryLauncherUsage(),
    host: inTauri ? tauriLauncherHost() : memoryLauncherHost(),
    device: wireDevice(hub.bridge, inTauri),
  };
}

/**
 * The page of the launcher window. The window is the panel: the backdrop and
 * the glass fill it, with rounded corners on a transparent window.
 */
export function LauncherRoot() {
  const [{ hub, usage, host, device }] = useState(wire);
  const session = useSession(hub.bridge);
  const shownAssistant = useShownAssistant(hub.bridge);
  const microphone = useMicrophoneMute(device.listeningApi);
  const commandKeys = useCommandKeysStatus(device.commandKeysApi);
  useShownAccent(hub.bridge, device.deviceOwner, false);
  const people = usePeople(hub.bridge, session.personId ?? "");
  const me = people.find((entry) => entry.personId === session.personId);
  // In a browser the launcher is always on show.
  const [active, setActive] = useState(!inTauri);

  useEffect(() => {
    // The window shows only the panel: nothing of the page paints behind it.
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  }, []);

  // The settings have a window of their own. It is the set-up again when home
  // does not know this computer any more.
  const openSettings = useCallback(
    () => host.handOver({ command: "open_settings" }),
    [host],
  );
  // The settings window asked for the update screen.
  const [updateAsked, setUpdateAsked] = useState<number>();
  useEffect(
    () =>
      device.appUpdateApi.onOpenUpdateScreen(() => setUpdateAsked(Date.now())),
    [device],
  );
  // Without a new version there is no upgrade that could run.
  const isUpdateOffered = useRef(false);
  isUpdateOffered.current = !!useAppUpdate(device.appUpdateApi)?.offered;
  // What another part of the app opens here, such as the card of a timer.
  const [areaAsked, setAreaAsked] = useState<{ key: string; at: number }>();
  useEffect(() => {
    if (!inTauri) return;
    return onLauncherCommand("launcher", (asked) => {
      if (asked.command === "open_area")
        setAreaAsked({ key: asked.area_key, at: Date.now() });
    });
  }, []);

  // The open view decides how large the window is.
  const [layout, setLayout] = useState<LauncherLayout>("list");
  const layoutNow = useRef<LauncherLayout>(layout);
  layoutNow.current = layout;
  const sized = useRef(false);
  const [sizes] = useState(layoutSizes);
  useEffect(() => {
    // The desktop says each size before the window gets it.
    const now = () => ({ width: innerWidth, height: innerHeight });
    const stop = host.onSizing((size) => sizes.giving(size, now()));
    const keep = () => {
      if (sizes.resized(layoutNow.current, now())) host.keepSize(now());
    };
    window.addEventListener("resize", keep);
    return () => {
      stop();
      window.removeEventListener("resize", keep);
    };
  }, [sizes, host]);
  useEffect(() => {
    if (sized.current || layout !== "list") host.setSize(sizes.of(layout));
    sized.current = true;
  }, [layout, sizes, host]);

  // Ctrl , opens the settings, as the Settings row shows.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && !event.altKey && event.key === ",") {
        event.preventDefault();
        openSettings();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [openSettings]);

  useEffect(() => {
    if (!inTauri) return;
    // A click elsewhere closes the launcher. What was typed in it stays.
    const stopFocusLost = host.onFocusLost(async () => {
      // The computer's password question takes the focus too: then it stays.
      // The desktop is asked, since the question can come before its status.
      if (isUpdateOffered.current) {
        const now = await device.appUpdateApi.read().catch(() => undefined);
        const kind = now?.upgrade.kind;
        if (kind === "waitingForPassword" || kind === "installing") return;
      }
      host.hide();
    });
    const stopOpen = host.onOpen(() => setActive(true));
    const on = () => setActive(true);
    const off = () => setActive(false);
    window.addEventListener("focus", on);
    window.addEventListener("blur", off);
    // Opened before this page listened, such as by `--open-launcher` at the
    // start of the app: the search line gets the keyboard now.
    if (document.hasFocus()) on();
    return () => {
      stopFocusLost();
      stopOpen();
      window.removeEventListener("focus", on);
      window.removeEventListener("blur", off);
    };
  }, [host, device]);

  return (
    <div
      className="h-screen w-screen text-text"
      style={{ clipPath: "inset(0 round var(--r-xl))" }}
    >
      <LauncherView
        bridge={hub.bridge}
        usage={usage}
        active={active}
        signedIn={session.signedIn}
        setUpNeeded={session.unauthenticated}
        assistantName={shownAssistant.name ?? "Assistant"}
        personId={session.personId ?? ""}
        personName={me?.name ?? ""}
        personAccent={typeof me?.accent === "string" ? me.accent : undefined}
        microphone={
          microphone && {
            ...microphone,
            keys: workingKeys(commandKeys, "toggle_mute")?.join(" "),
          }
        }
        areaAsked={areaAsked}
        appUpdateApi={device.appUpdateApi}
        updateAsked={updateAsked}
        renderArea={(request, shown) => (
          <LauncherArea
            bridge={hub.bridge}
            request={request}
            shown={shown}
            onOpenSettings={openSettings}
          />
        )}
        onOpenAssistant={() => host.openAssistant()}
        onOpenSettings={openSettings}
        onClose={() => host.hide()}
        onLayoutChange={setLayout}
      />
    </div>
  );
}
