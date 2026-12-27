import type { Bridge } from "@heem/bridge";
import { useEffect, useRef } from "react";
import { useSignInEnded } from "../notifications/useSignInEnded";
import { useSession } from "../screens/useSession";

/**
 * Calls the handler when what this device shows is no longer its person's: the
 * server does not know the device any more, somebody signs in anew, or the
 * server names another person.
 */
export function usePersonGone(bridge: Bridge, onGone: () => void) {
  useSignInEnded(bridge, onGone);
  const { personId } = useSession(bridge);
  const known = useRef(personId);
  useEffect(() => {
    if (personId === undefined) return;
    const before = known.current;
    known.current = personId;
    if (before !== undefined && before !== personId) onGone();
  }, [personId, onGone]);
}
