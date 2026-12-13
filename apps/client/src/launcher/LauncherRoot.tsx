import { useEffect, useState } from "react";
import { openBridge } from "../bridge";
import { createNotificationHub } from "../notificationHub";
import { usePeople } from "../screens/usePeople";
import { useSession } from "../screens/useSession";
import { LauncherView } from "./LauncherView";
import {
  type LauncherHost,
  memoryLauncherHost,
  tauriLauncherHost,
} from "./launcherHost";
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
};

// The launcher page has a bridge of its own: the desktop serves every page
// that asked, and this page's ids start in a range of their own.
function wire(): Wiring {
  return {
    hub: createNotificationHub(openBridge()),
    usage: inTauri ? tauriLauncherUsage() : memoryLauncherUsage(),
    host: inTauri ? tauriLauncherHost() : memoryLauncherHost(),
  };
}

/**
 * The page of the launcher window. The window is the panel: the backdrop and
 * the glass fill it, with rounded corners on a transparent window.
 */
export function LauncherRoot() {
  const [{ hub, usage, host }] = useState(wire);
  const session = useSession(hub.bridge);
  const people = usePeople(hub.bridge, session.personId ?? "");
  const me = people.find((entry) => entry.personId === session.personId);
  // In a browser the launcher is always on show.
  const [active, setActive] = useState(!inTauri);

  useEffect(() => {
    // The window shows only the panel: nothing of the page paints behind it.
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    const stopOpen = host.onOpen(() => setActive(true));
    const on = () => setActive(true);
    const off = () => setActive(false);
    window.addEventListener("focus", on);
    window.addEventListener("blur", off);
    return () => {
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
      <LauncherView
        bridge={hub.bridge}
        usage={usage}
        active={active}
        assistantName={session.assistantName ?? "Assistant"}
        personName={me?.name ?? ""}
        personAccent={typeof me?.accent === "string" ? me.accent : undefined}
        onOpenArea={(key) =>
          host.handOver({ command: "open_area", area_key: key })
        }
        onOpenSettings={() => host.handOver({ command: "open_settings" })}
        onClose={() => host.hide()}
      />
    </div>
  );
}
