import { useEffect, useRef } from "react";

/** x and y, in a box from 0 to (w, h): a slow loop that crosses the middle. */
export function useAutoMove(
  on: boolean,
  /** The room the thing may move in: its largest x and y. */
  room: () => { x: number; y: number } | null,
  set: (p: { x: number; y: number }) => void,
) {
  const roomRef = useRef(room);
  roomRef.current = room;
  const setRef = useRef(set);
  setRef.current = set;
  useEffect(() => {
    if (!on) return;
    const t0 = performance.now();
    let raf = 0;
    const loop = (now: number) => {
      raf = requestAnimationFrame(loop);
      const r = roomRef.current();
      if (!r) return;
      const t = now - t0;
      // Different periods, so the path is a slow figure, not a line.
      const u = 0.5 + 0.5 * Math.sin((t / 9000) * 2 * Math.PI);
      const v = 0.5 + 0.5 * Math.sin((t / 5500) * 2 * Math.PI + 1);
      setRef.current({ x: u * r.x, y: v * r.y });
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  }, [on]);
}
