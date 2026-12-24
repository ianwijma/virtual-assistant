import type { Bridge, DeviceWaitingChange } from "@heem/bridge";
import { useSyncExternalStore } from "react";

/**
 * Whether home can be reached: not yet known at start, `home` after a signed-in
 * welcome or a grant, `away` after a failed or lost connection. It stays away
 * while the core tries again.
 */
export type Reach = "unknown" | "home" | "away";

export type QuietState = {
  reach: Reach;
  /** When the saved copy was last up to date, in milliseconds. */
  copyUpToDateAt?: number;
  /** Every change in the outbox that counts as waiting, oldest first. */
  waitingChanges: readonly DeviceWaitingChange[];
  /** The changes that are marked "Waiting to send". */
  markedChangeIds: ReadonlySet<string>;
};

/**
 * Which changes of the outbox are marked and counted. The one place for that
 * choice: whether `clipboard.copied` and `timer.rang_on_device`, which the
 * device makes by itself, count is an open question with the owner.
 */
function countsAsWaiting(_change: DeviceWaitingChange): boolean {
  return true;
}

/**
 * The marks after the outbox or the reach changed. While away every waiting
 * change is marked. After that a mark stays until the change has left the
 * outbox. A change made while home is reachable is never marked, so nothing
 * flashes on a normal save.
 */
export function markedAfter(
  marked: ReadonlySet<string>,
  reach: Reach,
  waitingChanges: readonly DeviceWaitingChange[],
): ReadonlySet<string> {
  const ids = waitingChanges.map((change) => change.change_id);
  return new Set(reach === "away" ? ids : ids.filter((id) => marked.has(id)));
}

type QuietStore = {
  state: QuietState;
  listeners: Set<() => void>;
};

const stores = new WeakMap<Bridge, QuietStore>();

/**
 * Listen for the whole run of the page. Call it where the bridge is opened, as
 * `watchSession`: the session's messages come before any screen has mounted.
 */
export function watchQuietState(bridge: Bridge): QuietStore {
  const known = stores.get(bridge);
  if (known) return known;
  const store: QuietStore = {
    state: {
      reach: "unknown",
      waitingChanges: [],
      markedChangeIds: new Set(),
    },
    listeners: new Set(),
  };
  stores.set(bridge, store);
  const update = (change: Partial<QuietState>) => {
    const next = { ...store.state, ...change };
    next.markedChangeIds = markedAfter(
      next.markedChangeIds,
      next.reach,
      next.waitingChanges,
    );
    store.state = next;
    for (const listener of store.listeners) listener();
  };
  // A core without this message (the web admin's) answers with something else,
  // which is not listened for.
  const read = () => bridge.send("device_copy.sync_state_read", {});
  const reached = (reach: Reach) => {
    if (store.state.reach === reach) return;
    update({ reach });
    read();
  };
  bridge.on("device_copy.sync_state", (body) =>
    update({
      copyUpToDateAt: body.copy_up_to_date_at,
      waitingChanges: body.waiting_changes.filter(countsAsWaiting),
    }),
  );
  bridge.on("device_copy.sync_state_changed", () => read());
  bridge.on("session.welcome", (body) => {
    if (body.device !== undefined) reached("home");
  });
  bridge.on("signin.granted", () => reached("home"));
  bridge.on("session.connect_failed", () => reached("away"));
  read();
  return store;
}

export function useQuietState(bridge: Bridge): QuietState {
  const store = watchQuietState(bridge);
  return useSyncExternalStore(
    (listener) => {
      store.listeners.add(listener);
      return () => {
        store.listeners.delete(listener);
      };
    },
    () => store.state,
  );
}

/** Try the server again now, without waiting for the next attempt. */
export function tryAgain(bridge: Bridge): void {
  bridge.send("session.retry", {});
}
