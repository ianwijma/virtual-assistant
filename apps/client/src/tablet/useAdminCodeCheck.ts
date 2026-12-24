import type { Bridge } from "@heem/bridge";
import { useEffect, useMemo, useRef } from "react";
import { bridgeAdminCodeCheck } from "./adminCodeCheck";
import { adminWords } from "./adminWords";

/**
 * The server's check of an admin's code, for a sheet. An answer holds only for
 * the connection it was asked on. `onConnectionChange` is told each time that
 * one ends or another signs in.
 */
export function useAdminCodeCheck(
  bridge: Bridge,
  signedIn: boolean,
  onConnectionChange?: () => void,
) {
  const check = useMemo(() => bridgeAdminCodeCheck(bridge), [bridge]);
  const onChange = useRef(onConnectionChange);
  onChange.current = onConnectionChange;
  // The number goes up each time the connection changes, also when `signedIn`
  // never went false.
  const connection = useRef(0);
  useEffect(() => {
    // A message kept from before is handed over inside `on`: not a change.
    let armed = false;
    const changed = () => {
      if (!armed) return;
      connection.current += 1;
      onChange.current?.();
    };
    const stops = [
      bridge.on("session.connect_failed", changed),
      bridge.on("session.welcome", changed),
    ];
    armed = true;
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  return {
    // Sent only while signed in: the core would keep a message while it
    // connects, and send it after the sheet was closed.
    async requestCode(email: string): Promise<string | undefined> {
      if (!signedIn) return adminWords.unreachable;
      const answer = await check.requestCode(email);
      return answer === "asked" ? undefined : adminWords[answer];
    },
    async checkCode(
      email: string,
      code: string,
    ): Promise<{ problem: string } | { validForSeconds: number }> {
      if (!signedIn) return { problem: adminWords.unreachable };
      const asked = connection.current;
      const answer = await check.checkCode(email, code);
      // An answer from before a change of connection holds for nothing.
      if (asked !== connection.current)
        return { problem: adminWords.unreachable };
      if (answer.result !== "accepted")
        return { problem: adminWords[answer.result] };
      return { validForSeconds: answer.validForSeconds };
    },
  };
}
