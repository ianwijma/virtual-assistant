import type { Bridge } from "@heem/bridge";
import { WaitLine } from "@heem/ui";
import { useSyncExternalStore } from "react";
import { serverGate } from "./serverGate";

/**
 * The web admin's wait line: a read or a save is not answered yet. The half
 * second before it shows is the line's own. It lies over the top edge of the
 * nearest positioned element and moves nothing.
 */
export function AdminWaitLine({
  bridge,
  className = "",
}: {
  bridge: Bridge;
  className?: string;
}) {
  const gate = serverGate(bridge);
  const waiting = useSyncExternalStore(gate.onWaitingChange, gate.isWaiting);
  return waiting ? (
    <div
      className={`pointer-events-none absolute inset-x-[0] top-[0] z-[1] ${className}`}
    >
      <WaitLine />
    </div>
  ) : null;
}
