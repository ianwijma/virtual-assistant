import type { Bridge, Role } from "@heem/bridge";
import { OutOfReachBanner } from "@heem/ui";
import {
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";
import { isLocalMessage, tryAgain } from "./quietState";
import { onWelcome } from "./welcome";

/** Who the connection is signed in as. All absent before sign-in. */
type SignedInAs = { device?: string; person?: string; role?: Role };

const reloadPage = () => window.location.reload();

const rejecters = new WeakMap<Bridge, () => void>();

/**
 * Makes every unanswered request to the server rejectable: the reply of one is
 * lost with its connection, and a page that waits for it would wait for ever.
 * Gives the function that rejects them.
 */
function rejectOnLoss(bridge: Bridge): () => void {
  const known = rejecters.get(bridge);
  if (known) return known;
  const unanswered = new Set<(error: Error) => void>();
  const request = bridge.request.bind(bridge);
  bridge.request = (type, body) => {
    // The page's own core answers these, connection or not.
    if (isLocalMessage(type)) return request(type, body);
    return new Promise((resolve, reject) => {
      unanswered.add(reject);
      request(type, body)
        .then(resolve, reject)
        .finally(() => unanswered.delete(reject));
    });
  };
  const rejectAll = () => {
    for (const reject of unanswered) {
      reject(new Error("Home cannot be reached."));
    }
    unanswered.clear();
  };
  rejecters.set(bridge, rejectAll);
  return rejectAll;
}

/**
 * Whether the server is gone. Any welcome ends it, one without a device too:
 * the sign-in screen has none. A welcome after a loss is checked first: what
 * the panel read may be out of date, or no longer this person's to see. Then
 * the page is loaded again and the panel stays hidden until it is.
 */
function useServerGone(
  bridge: Bridge,
  panel: RefObject<HTMLDivElement | null>,
  panelOpen: boolean,
  reload: () => void,
) {
  const [gone, setGone] = useState(false);
  const signedInAs = useRef<SignedInAs>({});
  const latest = useRef({ panelOpen, reload });
  latest.current = { panelOpen, reload };
  // Wrapped on the first render: before any screen asks for anything.
  const [rejectUnanswered] = useState(() => rejectOnLoss(bridge));
  useEffect(() => {
    let lost = false;
    const back = (now: SignedInAs) => {
      signedInAs.current = now;
      lost = false;
      setGone(false);
    };
    const stops = [
      bridge.on("session.connect_failed", () => {
        lost = true;
        setGone(true);
        rejectUnanswered();
      }),
      onWelcome(bridge, ({ device, person, role }) => {
        const before = signedInAs.current;
        const same =
          before.device === device &&
          before.person === person &&
          before.role === role;
        // A save bar is there while a draft is not saved: the same person
        // keeps it.
        const draft = panel.current?.querySelector("[data-save-bar]") != null;
        if (
          lost &&
          latest.current.panelOpen &&
          (!same || (device !== undefined && !draft))
        ) {
          latest.current.reload();
          return;
        }
        back({ device, person, role });
      }),
      bridge.on("signin.granted", ({ device, person, role }) =>
        back({ device, person, role }),
      ),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, panel, rejectUnanswered]);
  return { gone, signedInAs };
}

/**
 * The web admin keeps nothing in the browser: while the server cannot be
 * reached it says so and shows no panel. The panel stays mounted, so a draft
 * that is not saved survives.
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
  const { gone, signedInAs } = useServerGone(bridge, panel, panelOpen, reload);
  const away = gone && panelOpen;
  // Before a sign-in the core has no wait of its own to end.
  const retry = () =>
    signedInAs.current.device === undefined ? reload() : tryAgain(bridge);
  return (
    <>
      {away ? (
        // Clear of a phone's notch: the panel is drawn edge to edge.
        <div className="pt-[env(safe-area-inset-top,0px)] pr-[env(safe-area-inset-right,0px)] pl-[env(safe-area-inset-left,0px)]">
          <OutOfReachBanner onTryAgain={retry} />
        </div>
      ) : null}
      <div ref={panel} hidden={away} className={away ? undefined : "contents"}>
        {children}
      </div>
    </>
  );
}
