import type { Bridge, VoiceState } from "@heem/bridge";

type Listener = (state: VoiceState) => void;
type VoiceStateStore = { latest: VoiceState; listeners: Set<Listener> };

const idle: VoiceState = { state: "idle" };

const stores = new WeakMap<Bridge, VoiceStateStore>();

/**
 * Keep what the device does for the whole run of the page: the latest
 * `voice.state`, or idle once the conversation is over. Nothing follows the
 * `voice.closed` of a conversation that a person ended, so that message counts
 * as idle itself. Call it where the bridge is opened.
 */
export function watchVoiceState(bridge: Bridge): VoiceStateStore {
  const known = stores.get(bridge);
  if (known) return known;
  const store: VoiceStateStore = { latest: idle, listeners: new Set() };
  stores.set(bridge, store);
  const change = (state: VoiceState) => {
    store.latest = state;
    for (const listener of store.listeners) listener(state);
  };
  const over = () => change(idle);
  bridge.on("voice.state", change);
  bridge.on("voice.closed", over);
  // The conversation is gone with its session.
  bridge.on("session.connect_failed", over);
  bridge.on("session.welcome", over);
  return store;
}

/**
 * Hear what the device does: at once what it does now, and then each change. A
 * figure takes a moment to load, and the state that came meanwhile is not sent
 * again.
 */
export function followVoiceState(
  bridge: Bridge,
  listener: Listener,
): () => void {
  const store = watchVoiceState(bridge);
  store.listeners.add(listener);
  listener(store.latest);
  return () => {
    store.listeners.delete(listener);
  };
}
