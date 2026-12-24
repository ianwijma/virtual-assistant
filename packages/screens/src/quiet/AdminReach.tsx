import type { Bridge } from "@heem/bridge";
import { OutOfReachBanner } from "@heem/ui";
import { type ReactNode, useEffect, useState } from "react";
import { tryAgain } from "./quietState";

/**
 * Whether the server is gone. Any welcome ends it, one without a device too:
 * the sign-in screen has none.
 */
function useServerGone(bridge: Bridge): boolean {
  const [gone, setGone] = useState(false);
  useEffect(() => {
    const stops = [
      bridge.on("session.connect_failed", () => setGone(true)),
      bridge.on("session.welcome", () => setGone(false)),
      bridge.on("signin.granted", () => setGone(false)),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);
  return gone;
}

/**
 * The web admin keeps nothing in the browser: while the server cannot be
 * reached it says so and shows no panel. The panel stays mounted, so a draft
 * that is not saved survives.
 */
export function AdminReach({
  bridge,
  panelOpen = true,
  children,
}: {
  bridge: Bridge;
  /** The start-up is over. Before that the start-up says itself what is wrong. */
  panelOpen?: boolean;
  children: ReactNode;
}) {
  const away = useServerGone(bridge) && panelOpen;
  return (
    <>
      {away ? <OutOfReachBanner onTryAgain={() => tryAgain(bridge)} /> : null}
      <div hidden={away} className={away ? undefined : "contents"}>
        {children}
      </div>
    </>
  );
}
