import type { Bridge } from "@heem/bridge";
import { useEffect, useState } from "react";

export type SessionFacts = {
  /** The signed-in person, from `session.welcome`. */
  personId?: string;
  /** The first assistant of `assistants.assigned`. */
  assistantId?: string;
  assistantName?: string;
  /** A signed-in session is open: from `session.welcome` to `session.connect_failed`. */
  signedIn: boolean;
};

/** What the server said about who is signed in and which assistant answers. */
export function useSession(bridge: Bridge): SessionFacts {
  const [facts, setFacts] = useState<SessionFacts>({ signedIn: false });
  useEffect(() => {
    const stops = [
      bridge.on("session.welcome", (body) =>
        setFacts((current) => ({
          ...current,
          personId: body.person ?? current.personId,
          signedIn: body.person !== undefined || current.personId !== undefined,
        })),
      ),
      // The connection dropped or could not open: no call can start or go on.
      bridge.on("session.connect_failed", () =>
        setFacts((current) => ({ ...current, signedIn: false })),
      ),
      // The welcome before sign-in names no person, and the grant that ends
      // the set-up is the message that carries the person of this device.
      bridge.on("signin.granted", (body) =>
        setFacts((current) => ({
          ...current,
          personId: body.person ?? current.personId,
          signedIn: true,
        })),
      ),
      bridge.on("assistants.assigned", (body) => {
        const first = body.assistants[0];
        if (first === undefined) return;
        setFacts((current) => ({
          ...current,
          assistantId: first.assistant,
          assistantName: first.name,
        }));
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);
  return facts;
}
