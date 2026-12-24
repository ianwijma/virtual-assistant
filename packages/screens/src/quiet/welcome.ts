import type { Bridge, Messages } from "@heem/bridge";

type Welcome = Messages["session.welcome"];
type Listener = (welcome: Welcome) => void;

const snapshots = new WeakMap<
  Bridge,
  { last?: Welcome; listeners: Set<Listener> }
>();

/**
 * `session.welcome` for all who need it at start. The bridge hands a welcome
 * that came early to one listener only; here the last one is kept and handed to
 * each that listens later.
 */
export function onWelcome(bridge: Bridge, listener: Listener): () => void {
  let snapshot = snapshots.get(bridge);
  if (!snapshot) {
    const made: { last?: Welcome; listeners: Set<Listener> } = {
      listeners: new Set(),
    };
    snapshot = made;
    snapshots.set(bridge, made);
    bridge.on("session.welcome", (welcome) => {
      made.last = welcome;
      for (const each of made.listeners) each(welcome);
    });
  }
  const { listeners } = snapshot;
  listeners.add(listener);
  if (snapshot.last) listener(snapshot.last);
  return () => {
    listeners.delete(listener);
  };
}
