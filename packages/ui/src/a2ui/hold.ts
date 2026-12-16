import { type PointerEvent, useRef } from "react";

/** How long a touch must stay down to count as a hold. */
const HOLD_MS = 500;

/**
 * A press and hold, or a right click, on a row. Spread `props` on the element
 * around the row. After a hold, `wasHeld()` is true once, so the click that
 * follows the lift can be left out.
 */
export function useHold(onHold?: () => void) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const held = useRef(false);
  const cancel = () => clearTimeout(timer.current);
  if (!onHold) return { props: {}, wasHeld: () => false };
  return {
    props: {
      onPointerDown: (event: PointerEvent) => {
        if (event.button !== 0) return;
        held.current = false;
        cancel();
        timer.current = setTimeout(() => {
          held.current = true;
          onHold();
        }, HOLD_MS);
      },
      onPointerUp: cancel,
      onPointerLeave: cancel,
      onPointerCancel: cancel,
      onContextMenu: (event: { preventDefault: () => void }) => {
        event.preventDefault();
        held.current = true;
        cancel();
        onHold();
      },
    },
    wasHeld: () => {
      const was = held.current;
      held.current = false;
      return was;
    },
  };
}
