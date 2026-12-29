import { useEffect, useRef } from "react";

const WALK_DELAY = 2000;

/**
 * The variant of the walk: `?walk` is "" (a personal device, the right code),
 * `?walk=refused` gives a wrong code first, `?walk=household` ends on the
 * waiting pane.
 */
export const walkVariant =
  import.meta.env.DEV && typeof location !== "undefined"
    ? (new URLSearchParams(location.search).get("walk") ?? "")
    : "";

/**
 * Walk mode (`?walk`): after about 2 s (or `delay`), do `action`, once for
 * each `key`. A `null` key waits. It lets the app go through its panes by
 * itself for a screenshot.
 */
export function useWalk(
  walk: boolean,
  key: string | null,
  action: () => void,
  delay = WALK_DELAY,
) {
  const latest = useRef(action);
  latest.current = action;
  useEffect(() => {
    if (!walk || key === null) return;
    const timer = setTimeout(() => latest.current(), delay);
    return () => clearTimeout(timer);
  }, [walk, key, delay]);
}
