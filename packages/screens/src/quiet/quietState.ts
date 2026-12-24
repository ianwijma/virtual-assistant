import type { Bridge, DeviceWaitingChange, Messages } from "@heem/bridge";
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
  /** Every change in the outbox, oldest first. */
  waitingChanges: readonly DeviceWaitingChange[];
  /** The changes that are marked "Waiting to send". */
  markedChangeIds: ReadonlySet<string>;
  /** Something asked of the server is not answered yet. */
  serverWaiting: boolean;
};

/** What the page's own core answers, without the server. */
const localMessages = ["device_copy.", "clipboard.device_", "session."];

/** What the device puts in the outbox by itself. */
const ownEventKinds = new Set(["clipboard.copied", "timer.rang_on_device"]);

/** Whether a change is in the count: only a person's changes are. */
export function countsAsWaiting(change: DeviceWaitingChange): boolean {
  return !ownEventKinds.has(change.event_kind);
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
 * Follows what waits for the server, by wrapping the bridge: every request the
 * server answers, until its reply, and a typed line, until the assistant
 * answers it. A lost connection ends every wait.
 */
function watchServerWaits(
  bridge: Bridge,
  changed: (serverWaiting: boolean) => void,
) {
  const waits = new Set<object>();
  let typedEnd: (() => void) | undefined;
  let typedId: number | undefined;
  const begin = () => {
    const wait = {};
    waits.add(wait);
    changed(true);
    return () => {
      waits.delete(wait);
      changed(waits.size > 0);
    };
  };
  const answered = () => {
    typedEnd?.();
    typedEnd = undefined;
  };
  const request = bridge.request.bind(bridge);
  bridge.request = (type, body) => {
    const reply = request(type, body);
    if (localMessages.some((start) => type.startsWith(start))) return reply;
    return reply.finally(begin());
  };
  const send = bridge.send.bind(bridge);
  bridge.send = (type, body, options) => {
    const id = send(type, body, options);
    if (type === "voice.typed") {
      answered();
      typedId = id;
      typedEnd = begin();
    }
    return id;
  };
  bridge.on("voice.text", (line) => {
    if (line.from === "assistant") answered();
  });
  bridge.on("a2ui.card", answered);
  bridge.on("voice.closed", answered);
  // A refused line. `error` is not one of the typed messages. `subscribe` would
  // take the messages that are kept for later listeners.
  bridge.on("error" as keyof Messages, (_, envelope) => {
    if (envelope.re === typedId) answered();
  });
  bridge.on("session.connect_failed", () => {
    typedEnd = undefined;
    waits.clear();
    changed(false);
  });
}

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
      serverWaiting: false,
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
  // One read at a time: an older reply must not land after a newer one. A
  // change during a read is read again after it. A core without this message
  // (the web admin's) answers with something else, which is not listened for.
  let reading = false;
  let stale = false;
  const request = bridge.request.bind(bridge);
  const read = () => {
    if (reading) {
      stale = true;
      return;
    }
    reading = true;
    const done = () => {
      reading = false;
      if (!stale) return;
      stale = false;
      read();
    };
    request("device_copy.sync_state_read", {}).then(done, done);
  };
  const reached = (reach: Reach) => {
    if (store.state.reach === reach) return;
    update({ reach });
    read();
  };
  bridge.on("device_copy.sync_state", (body) =>
    update({
      copyUpToDateAt: body.copy_up_to_date_at,
      waitingChanges: body.waiting_changes,
    }),
  );
  bridge.on("device_copy.sync_state_changed", () => read());
  bridge.on("session.welcome", (body) => {
    if (body.device !== undefined) reached("home");
  });
  bridge.on("signin.granted", () => reached("home"));
  bridge.on("session.connect_failed", () => reached("away"));
  watchServerWaits(bridge, (serverWaiting) => {
    if (store.state.serverWaiting !== serverWaiting) {
      update({ serverWaiting });
    }
  });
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
