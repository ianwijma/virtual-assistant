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
      // The identity the device kept from its last sign-in answers offline:
      // it stands in until a live welcome, grant or assignment names it.
      bridge.on("device_copy.identity", (body) =>
        setFacts((current) => ({
          ...current,
          personId: current.personId ?? body.person_id,
          assistantId: current.assistantId ?? body.assistant_id,
        })),
      ),
      bridge.on("session.welcome", (body) =>
        setFacts((current) => ({
          ...current,
          // A household device has no person: the live welcome replaces any
          // kept person, and a device ID is what marks the session signed in.
          personId: body.person,
          signedIn: body.device !== undefined,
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
          personId: body.person,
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
    bridge.send("device_copy.identity_read", {});
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);
  return facts;
}
