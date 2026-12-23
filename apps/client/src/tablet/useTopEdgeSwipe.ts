import { useEffect } from "react";

/**
 * How near the top edge a touch must start, in CSS px. Android keeps the first
 * 24 px for its status bar, which takes a touch there before the page sees it,
 * so the band runs a little further down.
 */
const EDGE_PX = 64;
/** How far down it must travel, in CSS px. */
const DISTANCE_PX = 80;

/** Calls `onSwipe` when a touch that starts at the top edge is dragged down. */
export function useTopEdgeSwipe(onSwipe: () => void): void {
  useEffect(() => {
    let startY: number | undefined;
    const start = (event: TouchEvent) => {
      const touch = event.touches[0];
      startY = touch && touch.clientY <= EDGE_PX ? touch.clientY : undefined;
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
