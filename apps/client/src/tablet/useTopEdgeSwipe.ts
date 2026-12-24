import { useEffect } from "react";

/**
 * How near the top a touch must start, in CSS px, counted from below the top
 * safe-area inset: a status bar or cutout takes touches before the page does.
 */
const EDGE_PX = 64;
/** How far down it must travel, in CSS px. */
const DISTANCE_PX = 80;

/** The height of `--safe-top`, which only layout can resolve. */
function safeTop(): number {
  const probe = document.createElement("div");
  probe.style.cssText =
    "position:fixed;visibility:hidden;height:var(--safe-top,0px)";
  document.body.append(probe);
  const height = probe.offsetHeight;
  probe.remove();
  return height;
}

/**
 * Calls `onSwipe` when a touch that starts at the top edge is dragged down.
 * Without one, nothing is listened to.
 */
export function useTopEdgeSwipe(onSwipe: (() => void) | undefined): void {
  useEffect(() => {
    if (!onSwipe) return;
    let startY: number | undefined;
    const start = (event: TouchEvent) => {
      const touch = event.touches[0];
      startY =
        touch && touch.clientY <= safeTop() + EDGE_PX
          ? touch.clientY
          : undefined;
    };
    const move = (event: TouchEvent) => {
      const touch = event.touches[0];
      if (startY === undefined || !touch) return;
      if (touch.clientY - startY >= DISTANCE_PX) {
        startY = undefined;
        onSwipe();
      }
    };
    const end = () => {
      startY = undefined;
    };
    window.addEventListener("touchstart", start, { passive: true });
    window.addEventListener("touchmove", move, { passive: true });
    window.addEventListener("touchend", end, { passive: true });
    window.addEventListener("touchcancel", end, { passive: true });
    return () => {
      window.removeEventListener("touchstart", start);
      window.removeEventListener("touchmove", move);
      window.removeEventListener("touchend", end);
      window.removeEventListener("touchcancel", end);
    };
  }, [onSwipe]);
}
