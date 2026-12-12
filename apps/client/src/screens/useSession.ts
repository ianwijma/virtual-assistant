import type { Bridge } from "@heem/bridge";
import { useEffect, useState } from "react";

export type SessionFacts = {
  /** The signed-in person, from `session.welcome`. */
  personId?: string;
  /** The first assistant of `assistants.assigned`. */
  assistantId?: string;
  assistantName?: string;
};

/** What the server said about who is signed in and which assistant answers. */
export function useSession(bridge: Bridge): SessionFacts {
  const [facts, setFacts] = useState<SessionFacts>({});
  useEffect(() => {
    const stops = [
      bridge.on("session.welcome", (body) =>
        setFacts((current) => ({
          ...current,
          personId: body.person ?? current.personId,
        })),
      ),
      // The welcome before sign-in names no person, and the grant that ends
      // the set-up is the message that carries the person of this device.
      bridge.on("signin.granted", (body) =>
        setFacts((current) => ({
          ...current,
          personId: body.person ?? current.personId,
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
