import type { Bridge } from "@heem/bridge";
import { OutOfReachBanner } from "@heem/ui";
import type { ReactNode } from "react";
import { tryAgain, useQuietState } from "./quietState";

/**
 * The web admin keeps nothing in the browser: while the server cannot be
 * reached it says so and shows no panel. The panel stays mounted, so a draft
 * that is not saved survives.
 */
export function AdminReach({
  bridge,
  children,
}: {
  bridge: Bridge;
  children: ReactNode;
}) {
  const away = useQuietState(bridge).reach === "away";
  return (
    <>
      {away ? <OutOfReachBanner onTryAgain={() => tryAgain(bridge)} /> : null}
      <div hidden={away} className={away ? undefined : "contents"}>
        {children}
      </div>
    </>
  );
}
