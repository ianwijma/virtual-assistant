import { useEffect, useRef, useState } from "react";

/** How long a card waits for the sync to bring what it points at. */
const SYNC_WAIT_MS = 5000;

/**
 * Whether to keep waiting for what a card points at, or to say it is gone. A
 * card can arrive before the sync, so an id that is not here yet is waited for.
 * One that was here and is not any more was deleted.
 */
export function useStillThere(found: boolean): "here" | "waiting" | "gone" {
  const wasHere = useRef(false);
  const [late, setLate] = useState(false);
  if (found) wasHere.current = true;
  useEffect(() => {
    const timer = setTimeout(() => setLate(true), SYNC_WAIT_MS);
    return () => clearTimeout(timer);
  }, []);
  if (found) return "here";
  return late || wasHere.current ? "gone" : "waiting";
}
