import type { Bridge, Role } from "@heem/bridge";
import { OutOfReachBanner } from "@heem/ui";
import {
  createContext,
  type ReactNode,
  type RefObject,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { serverGate } from "./serverGate";
import { onWelcome } from "./welcome";

/** What a welcome says: who is signed in, and which server it is. */
type Greeting = {
  device?: string;
  person?: string;
  role?: Role;
  server_version?: string;
};

type TextField = HTMLInputElement | HTMLTextAreaElement;

/** How long a lost connection may take to mend before the panel says so. */
const MEND_WAIT_MS = 20_000;

/** How long the server gets to answer when the page is seen again. */
const PROBE_WAIT_MS = 3000;

/** The same while it still works on a request, such as mailing a code. */
const BUSY_PROBE_WAIT_MS = 15_000;

/** How long one asked-for connection may take before another is asked for. */
const CONNECT_WAIT_MS = 2000;

/** After this long without a connection, what a page read is out of date. */
const STALE_AFTER_MS = 60_000;

const reloadPage = () => window.location.reload();

const RefreshCount = createContext(0);

/**
 * Goes up when the connection came back and what the panel read may be out of
 * date or cut off, while nothing is being typed. Give it as a `key` to a page
 * that reads when it mounts, or read a list again when it changes.
 */
export const useRefreshCount = () => useContext(RefreshCount);

/**
 * Whether the person is in the middle of something: a draft that is not saved,
 * an open sheet, or a field they typed in that still holds text.
 */
function isBeingEdited(typedIn: ReadonlySet<TextField>) {
  return (
    document.querySelector(
      "[data-save-bar], [role=dialog], [role=alertdialog]",
    ) !== null ||
    [...typedIn].some((field) => field.isConnected && field.value !== "")
  );
}

/**
 * Follows the connection of the panel. A lost one is mended without loading
 * the page again: the core tries again by itself, and at once when the page is
 * seen again or the device is back online. A phone may close a connection
 * without a word while the page is hidden, so a page that is seen again also
 * asks the server for a sign of life.
 *
 * The page is loaded again only when the welcome is for someone else, whose
 * panel this is not, or when the server was updated and nothing is being typed.
 */
function useConnection(
  bridge: Bridge,
  panel: RefObject<HTMLDivElement | null>,
  panelOpen: boolean,
  reload: () => void,
) {
  const [gone, setGone] = useState(false);
  const [refreshCount, setRefreshCount] = useState(0);
  const latest = useRef({ panelOpen, reload });
  latest.current = { panelOpen, reload };
  // Wrapped on the first render: before any screen asks for anything.
  const [gate] = useState(() => serverGate(bridge));
  const connectAnew = useRef(() => {});

  useEffect(() => {
    let greeting: Greeting | undefined;
    let lost = false;
    /** Since when nothing new could come in. */
    let outOfDateSince = 0;
    let hiddenSince: number | undefined;
    let mendTimer: ReturnType<typeof setTimeout> | undefined;
    let probeTimer: ReturnType<typeof setTimeout> | undefined;
    /** 0 when no connection is being made for the page. */
    let askedToConnectAt = 0;
    const typedIn = new Set<TextField>();

    // The panel says so only when the person has seen it lost for a while.
    const giveMendTime = () => {
      clearTimeout(mendTimer);
      mendTimer = setTimeout(() => {
        if (!lost || document.visibilityState === "hidden") return;
        gate.giveUp();
        setGone(true);
      }, MEND_WAIT_MS);
    };
    const lose = () => {
      clearTimeout(probeTimer);
      probeTimer = undefined;
      gate.lose();
      if (lost) return;
      lost = true;
      outOfDateSince = hiddenSince ?? Date.now();
      giveMendTime();
    };
    const back = () => {
      lost = false;
      clearTimeout(mendTimer);
      gate.open();
      setGone(false);
    };
    connectAnew.current = () => {
      // Several events come together when a page is seen again: ask once.
      if (Date.now() - askedToConnectAt < CONNECT_WAIT_MS) return;
      askedToConnectAt = Date.now();
      // The page's own server. It replaces an attempt that hangs too.
      bridge.send("session.connect", { address: window.location.host });
    };

    const probe = () => {
      if (probeTimer !== undefined || !greeting) return;
      const waitMs =
        gate.unansweredCount() > 0 ? BUSY_PROBE_WAIT_MS : PROBE_WAIT_MS;
      const timer = setTimeout(() => {
        lose();
        connectAnew.current();
      }, waitMs);
      probeTimer = timer;
      const answered = () => {
        clearTimeout(timer);
        if (probeTimer === timer) probeTimer = undefined;
      };
      bridge.request("health.ping", {}).then(answered, answered);
    };
    const seenAgain = () => {
      if (document.visibilityState === "hidden") {
        hiddenSince ??= Date.now();
        return;
      }
      if (lost) {
        giveMendTime();
        connectAnew.current();
      } else probe();
      hiddenSince = undefined;
    };
    const typed = (event: Event) => {
      const field = event.target;
      if (
        field instanceof HTMLInputElement ||
        field instanceof HTMLTextAreaElement
      ) {
        typedIn.add(field);
      }
    };

    const stops = [
      bridge.on("session.connect_failed", () => {
        askedToConnectAt = 0;
        lose();
      }),
      onWelcome(bridge, ({ device, person, role, server_version }) => {
        askedToConnectAt = 0;
        const before = greeting;
        greeting = { device, person, role, server_version };
        if (!lost || !latest.current.panelOpen) {
          back();
          return;
        }
        const same =
          before?.device === device &&
          before?.person === person &&
          before?.role === role;
        const edited = isBeingEdited(typedIn);
        const updated = before?.server_version !== server_version;
        if (!same || (updated && !edited)) {
          // Hidden until it is loaded: it may not be this person's to see.
          setGone(true);
          latest.current.reload();
          return;
        }
        const outOfDate =
          gate.cutOff() || Date.now() - outOfDateSince > STALE_AFTER_MS;
        back();
        if (outOfDate && !edited) setRefreshCount((count) => count + 1);
      }),
      bridge.on("signin.granted", ({ device, person, role }) => {
        greeting = { ...greeting, device, person, role };
        back();
      }),
    ];
    const shown = panel.current;
    shown?.addEventListener("input", typed);
    document.addEventListener("visibilitychange", seenAgain);
    window.addEventListener("pageshow", seenAgain);
    window.addEventListener("online", seenAgain);
    return () => {
      for (const stop of stops) stop();
      clearTimeout(mendTimer);
      clearTimeout(probeTimer);
      shown?.removeEventListener("input", typed);
      document.removeEventListener("visibilitychange", seenAgain);
      window.removeEventListener("pageshow", seenAgain);
      window.removeEventListener("online", seenAgain);
    };
  }, [bridge, panel, gate]);
  return { gone, refreshCount, connectAnew };
}

/**
 * Keeps the web admin's panel through a lost connection. One that is mended
 * within a moment is not shown at all. After that the panel says that home
 * cannot be reached and is hidden, but it stays mounted, so whatever was typed
 * is there when the connection is back.
 */
export function AdminReach({
  bridge,
  panelOpen = true,
  reload = reloadPage,
  children,
}: {
  bridge: Bridge;
  /** The start-up is over. Before that the start-up says itself what is wrong. */
  panelOpen?: boolean;
  /** Load the page again. */
  reload?: () => void;
  children: ReactNode;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const { gone, refreshCount, connectAnew } = useConnection(
    bridge,
    panel,
    panelOpen,
    reload,
  );
  const away = gone && panelOpen;
  return (
    <RefreshCount value={refreshCount}>
      {away ? (
        // Clear of a phone's notch: the panel is drawn edge to edge.
        <div className="pt-[env(safe-area-inset-top,0px)] pr-[env(safe-area-inset-right,0px)] pl-[env(safe-area-inset-left,0px)]">
          <OutOfReachBanner onTryAgain={() => connectAnew.current()} />
        </div>
      ) : null}
      <div ref={panel} hidden={away} className={away ? undefined : "contents"}>
        {children}
      </div>
    </RefreshCount>
  );
}
