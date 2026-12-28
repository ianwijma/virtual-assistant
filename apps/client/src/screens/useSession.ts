import type { Bridge } from "@heem/bridge";
import { onWelcome } from "@heem/screens";
import { useSyncExternalStore } from "react";
import { rejectsDevice } from "../rejectsDevice";

export type SessionFacts = {
  /** The signed-in person, from `session.welcome`. */
  personId?: string;
  /**
   * The server said that this is a household device: a welcome or grant that
   * knows it and names no person, or the kept identity saying so. A missing
   * person alone does not.
   */
  household?: boolean;
  /** This device's id, from `session.welcome` or the kept identity. */
  deviceId?: string;
  /** The first assistant of `assistants.assigned`. */
  assistantId?: string;
  assistantName?: string;
  /** Every assistant of `assistants.assigned`, in the server's order. */
  assistants?: { assistantId: string; name: string }[];
  /** A signed-in session is open: from `session.welcome` to `session.connect_failed`. */
  signedIn: boolean;
  /**
   * Who is signed in is known: the kept identity was read, or a live welcome
   * or grant named it. Until then an absent person means nothing.
   */
  identityKnown: boolean;
  /** The latest welcome carried no device: the server did not accept the credential. */
  unauthenticated: boolean;
};

type SessionStore = {
  facts: SessionFacts;
  listeners: Set<() => void>;
};

const stores = new WeakMap<Bridge, SessionStore>();

/**
 * Listen to the session's messages for the whole run of the page. Call it where
 * the bridge is opened: the desktop hands a page that comes late the latest
 * session state as soon as the page is ready, before any screen has mounted.
 */
export function watchSession(bridge: Bridge): SessionStore {
  const known = stores.get(bridge);
  if (known) return known;
  const store: SessionStore = {
    facts: { signedIn: false, identityKnown: false, unauthenticated: false },
    listeners: new Set(),
  };
  stores.set(bridge, store);
  // Keeps the welcome for what asks for it later, such as the version line.
  onWelcome(bridge, () => {});
  const update = (change: (current: SessionFacts) => SessionFacts) => {
    store.facts = change(store.facts);
    for (const listener of store.listeners) listener();
  };
  // The identity the device kept from its last sign-in answers offline: it
  // stands in until a live welcome, grant or assignment names it.
  bridge.on("device_copy.identity", (body) =>
    update((current) => ({
      ...current,
      // A kept identity names a device; one without a device names no one.
      identityKnown: current.identityKnown || body.device_id !== undefined,
      deviceId: current.deviceId ?? body.device_id,
      personId: current.personId ?? body.person_id,
      household: current.household ?? body.household,
      assistantId: current.assistantId ?? body.assistant_id,
    })),
  );
  bridge.on("session.welcome", (body) =>
    update((current) => {
      // A welcome with no device is not signed in: it says nothing about who
      // this device is, so it never turns an absent person into a household.
      // What was that person's goes: nobody is known here now.
      if (!body.device && !rejectsDevice(body)) return current;
      if (!body.device)
        return {
          ...current,
          signedIn: false,
          unauthenticated: true,
          personId: undefined,
          assistantId: undefined,
          assistantName: undefined,
          assistants: undefined,
        };
      // A household device has no person: the authenticated welcome replaces
      // any kept person, and a device ID is what marks the session signed in.
      return {
        ...current,
        identityKnown: true,
        unauthenticated: false,
        personId: body.person,
        household: body.person === undefined,
        deviceId: body.device,
        signedIn: true,
      };
    }),
  );
  // The connection dropped or could not open: no call can start or go on.
  bridge.on("session.connect_failed", () =>
    update((current) => ({ ...current, signedIn: false })),
  );
  // The welcome before sign-in names no person, and the grant that ends
  // the set-up is the message that carries the person of this device.
  bridge.on("signin.granted", (body) =>
    update((current) => ({
      ...current,
      identityKnown: true,
      unauthenticated: false,
      personId: body.person,
      household: body.person === undefined,
      deviceId: body.device,
      signedIn: true,
    })),
  );
  bridge.on("assistants.assigned", (body) => {
    // None any more: the last one was taken off this device.
    const first = body.assistants[0];
    update((current) => ({
      ...current,
      assistantId: first?.assistant,
      assistantName: first?.name,
      assistants: body.assistants.map((entry) => ({
        assistantId: entry.assistant,
        name: entry.name,
      })),
    }));
  });
  bridge.send("device_copy.identity_read", {});
  return store;
}

/**
 * Names the sign-in that this device has now: the same in every window, and
 * another one after a sign-out or a change of person. Undefined without one.
 */
export function signInOf({
  deviceId,
  personId,
  unauthenticated,
}: SessionFacts): string | undefined {
  if (unauthenticated || deviceId === undefined) return undefined;
  return `${deviceId} ${personId ?? ""}`;
}

/** What the server said about who is signed in and which assistant answers. */
export function useSession(bridge: Bridge): SessionFacts {
  const store = watchSession(bridge);
  return useSyncExternalStore(
    (listener) => {
      store.listeners.add(listener);
      return () => {
        store.listeners.delete(listener);
      };
    },
    () => store.facts,
  );
}
