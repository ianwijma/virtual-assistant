import { useEffect, useRef } from "react";

const WALK_DELAY = 2000;

/**
 * Walk mode (`?walk`): after about 2 s, do `action`, once for each `key`.
 * A `null` key waits. It lets the app go through its panes by itself for a
 * screenshot.
 */
export function useWalk(walk: boolean, key: string | null, action: () => void) {
  const latest = useRef(action);
  latest.current = action;
  useEffect(() => {
    if (!walk || key === null) return;
    const timer = setTimeout(() => latest.current(), WALK_DELAY);
    return () => clearTimeout(timer);
  }, [walk, key]);
}
