import type { Bridge, Role } from "@heem/bridge";
import { OutOfReachBanner } from "@heem/ui";
import {
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";
import { tryAgain } from "./quietState";

/** Who the connection is signed in as. All absent before sign-in. */
type SignedInAs = { device?: string; person?: string; role?: Role };

const reloadPage = () => window.location.reload();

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
      }),
      bridge.on("session.welcome", ({ device, person, role }) => {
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
  }, [bridge, panel]);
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
      {away ? <OutOfReachBanner onTryAgain={retry} /> : null}
      <div ref={panel} hidden={away} className={away ? undefined : "contents"}>
        {children}
      </div>
    </>
  );
}
