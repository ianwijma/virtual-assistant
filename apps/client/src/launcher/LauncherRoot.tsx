import { useEffect, useRef, useState } from "react";
import { useShownAccent } from "../accent/useShownAccent";
import { openBridge } from "../bridge";
import { useVoiceRecorded } from "../enrolment/useVoiceRecorded";
import { createNotificationHub } from "../notificationHub";
import { usePeople } from "../screens/usePeople";
import { useSession } from "../screens/useSession";
import { useShownAssistant } from "../screens/useShownAssistant";
import {
  SettingsView,
  useCommandKeysStatus,
  useHouseholdDevices,
  useMicrophoneMute,
  workingKeys,
} from "../settings";
import { LauncherArea } from "./LauncherArea";
import { LauncherView } from "./LauncherView";
import {
  type LauncherHost,
  memoryLauncherHost,
  tauriLauncherHost,
} from "./launcherHost";
import { type LauncherLayout, layoutSizes } from "./layoutSizes";
import { type SettingsWiring, wireSettings } from "./settingsWiring";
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
  settings: SettingsWiring;
};

/** The settings stay open for this long after the window is hidden. */
const rememberMs = 60_000;

// The launcher page has a bridge of its own: the desktop serves every page
// that asked, and this page's ids start in a range of their own.
function wire(): Wiring {
  const hub = createNotificationHub(openBridge());
  return {
    hub,
    usage: inTauri ? tauriLauncherUsage() : memoryLauncherUsage(),
    host: inTauri ? tauriLauncherHost() : memoryLauncherHost(),
    settings: wireSettings(hub.bridge, inTauri),
  };
}

/**
 * The page of the launcher window. The window is the panel: the backdrop and
 * the glass fill it, with rounded corners on a transparent window.
 */
export function LauncherRoot() {
  const [{ hub, usage, host, settings }] = useState(wire);
  const session = useSession(hub.bridge);
  const voiceRecorded = useVoiceRecorded(hub.bridge);
  const shownAssistant = useShownAssistant(hub.bridge);
  const microphone = useMicrophoneMute(settings.listeningApi);
  const commandKeys = useCommandKeysStatus(settings.commandKeysApi);
  const { householdAccent, accentWhenFollowing } = useShownAccent(
    hub.bridge,
    settings.deviceOwner,
    false,
  );
  const people = usePeople(hub.bridge, session.personId ?? "");
  const me = people.find((entry) => entry.personId === session.personId);
  // In a browser the launcher is always on show.
  const [active, setActive] = useState(!inTauri);

  useEffect(() => {
    // The window shows only the panel: nothing of the page paints behind it.
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  }, []);

  // The settings are a view of this window: it grows while they show.
  const [settingsOpen, setSettingsOpen] = useState(false);
  const householdDevices = useHouseholdDevices(
    hub.bridge,
    session.personId,
    session.signedIn,
    active && settingsOpen,
  );
  const [leaveRequest, setLeaveRequest] = useState(0);
  const settingsOpenNow = useRef(false);
  settingsOpenNow.current = settingsOpen;
  const unsavedNow = useRef(false);
  // A click away asked the question: after the answer the window hides.
  const hideAfterLeave = useRef(false);
  const closedAt = useRef<number | undefined>(undefined);
  const sized = useRef(false);

  // The open view decides how large the window is.
  const [viewLayout, setViewLayout] = useState<LauncherLayout>("list");
  const layout = settingsOpen ? "settings" : viewLayout;
  const layoutNow = useRef<LauncherLayout>(layout);
  layoutNow.current = layout;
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

  // Away from the window for a minute: the settings are closed too.
  useEffect(() => {
    if (!active) {
      closedAt.current = Date.now();
      return;
    }
    const away = closedAt.current;
    if (
      away !== undefined &&
      Date.now() - away > rememberMs &&
      !unsavedNow.current
    ) {
      setSettingsOpen(false);
    }
  }, [active]);

  // Ctrl , opens the settings, as the Settings row shows.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (settingsOpenNow.current) return;
      if (event.ctrlKey && !event.altKey && event.key === ",") {
        event.preventDefault();
        setSettingsOpen(true);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    // A click elsewhere closes the launcher; unsaved settings ask first.
    const stopFocusLost = host.onFocusLost(() => {
      if (settingsOpenNow.current && unsavedNow.current) {
        hideAfterLeave.current = true;
        setLeaveRequest((count) => count + 1);
      } else {
        host.hide();
      }
    });
    // Opening again keeps a pending hide: Discard and Save still hide.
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
  }, [host]);

  return (
    <div
      className="h-screen w-screen text-text"
      style={{ clipPath: "inset(0 round var(--r-xl))" }}
    >
      <div className={settingsOpen ? "hidden" : "h-full w-full"}>
        <LauncherView
          bridge={hub.bridge}
          usage={usage}
          active={active && !settingsOpen}
          signedIn={session.signedIn}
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
          renderArea={(request, shown) => (
            <LauncherArea
              bridge={hub.bridge}
              request={request}
              shown={shown && !settingsOpen}
              onOpenSettings={() => setSettingsOpen(true)}
            />
          )}
          onOpenAssistant={() => host.openAssistant()}
          onOpenSettings={() => setSettingsOpen(true)}
          onClose={() => host.hide()}
          onLayoutChange={setViewLayout}
        />
      </div>
      {settingsOpen ? (
        <div className="h-full w-full bg-bg">
          <SettingsView
            store={settings.store}
            householdDevices={householdDevices}
            assistants={shownAssistant.assistants}
            commandKeysApi={settings.commandKeysApi}
            assistantWindowApi={settings.assistantWindowApi}
            listeningApi={settings.listeningApi}
            cardTextApi={settings.cardTextApi}
            voiceRecorded={voiceRecorded}
            accent={{ device: "desktop", householdAccent, accentWhenFollowing }}
            feedback={{ bridge: hub.bridge, deviceForm: "desktop" }}
            active={active}
            leaveRequest={leaveRequest}
            onUnsavedChanges={(unsaved) => {
              unsavedNow.current = unsaved;
            }}
            onStay={() => {
              hideAfterLeave.current = false;
            }}
            onLeave={() => {
              unsavedNow.current = false;
              setSettingsOpen(false);
              if (hideAfterLeave.current) {
                hideAfterLeave.current = false;
                host.hide();
              }
            }}
          />
        </div>
      ) : null}
    </div>
  );
}
