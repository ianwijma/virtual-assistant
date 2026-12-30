import type {
  Bridge,
  DeviceRefusedChange,
  DeviceWaitingChange,
  Messages,
} from "@heem/bridge";
import { useSyncExternalStore } from "react";

/**
 * Whether home can be reached: not yet known at start, `home` after a signed-in
 * welcome or a grant, `away` after a failed or lost connection. It stays away
 * while the core tries again.
 */
export type Reach = "unknown" | "home" | "away";

export type QuietState = {
  reach: Reach;
  /**
   * While away: home answered the last attempt, on an older version than this app.
   * Nothing is sent to it.
   */
  isHomeOlder: boolean;
  /** When the saved copy was last up to date, in milliseconds. */
  copyUpToDateAt?: number;
  /** Every change in the outbox, oldest first. */
  waitingChanges: readonly DeviceWaitingChange[];
  /** The changes the server refused, until the person chooses; newest first. */
  refusedChanges: readonly DeviceRefusedChange[];
  /** The changes that are marked "Waiting to send". */
  markedChangeIds: ReadonlySet<string>;
  /** Something asked of the server is not answered yet. */
  serverWaiting: boolean;
};

/** What the page's own core answers, without the server. */
const localMessages = ["device_copy.", "clipboard.device_", "session."];

export function isLocalMessage(type: string): boolean {
  return localMessages.some((start) => type.startsWith(start));
}

/** What the device puts in the outbox by itself. */
const ownEventKinds = new Set([
  "clipboard.copied",
  "timer.rang_on_device",
  "timer.rang_after_snooze",
]);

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
 * server answers, until its reply, a typed line, until the assistant answers
 * it, and a press on Summarise, until its turn answers. A lost connection ends
 * every wait, and what is asked before it is back starts none: the core drops
 * it.
 */
function watchServerWaits(
  bridge: Bridge,
  changed: (serverWaiting: boolean) => void,
) {
  const waits = new Set<object>();
  let typedEnd: (() => void) | undefined;
  let typedId: number | undefined;
  /** The presses on Summarise that are not answered, by message id. */
  const summaries = new Map<number, { end: () => void; started: boolean }>();
  let lost = false;
  const begin = () => {
    if (lost) return () => {};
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
  // Output of the assistant: it also ends the summaries whose turn has started.
  const output = () => {
    answered();
    for (const [id, summary] of summaries) {
      if (!summary.started) continue;
      summary.end();
      summaries.delete(id);
    }
  };
  const request = bridge.request.bind(bridge);
  bridge.request = (type, body) => {
    const reply = request(type, body);
    if (isLocalMessage(type)) return reply;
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
    if (type === "email.summarise") {
      summaries.set(id, { end: begin(), started: false });
    }
    return id;
  };
  bridge.on("voice.text", (line) => {
    if (line.from === "assistant") output();
  });
  bridge.on("a2ui.card", output);
  bridge.on("a2ui.values", output);
  bridge.on("voice.closed", output);
  const settle = (re: number | undefined) => {
    if (re === undefined) return;
    if (re === typedId) answered();
    summaries.get(re)?.end();
    summaries.delete(re);
  };
  // A refused line or press. `error` is not one of the typed messages.
  // `subscribe` would take the messages that are kept for later listeners.
  bridge.on("error" as keyof Messages, (_, envelope) => settle(envelope.re));
  bridge.on("email.email", (body, envelope) => {
    if (!body.email) settle(envelope.re);
  });
  bridge.on("email.turn_busy", (_, envelope) => settle(envelope.re));
  // The turn starts: the wait lasts until its first output.
  bridge.on("email.summary_started", (_, envelope) => {
    const summary = summaries.get(envelope.re ?? -1);
    if (summary) summary.started = true;
  });
  bridge.on("session.welcome", () => {
    lost = false;
  });
  bridge.on("session.connect_failed", () => {
    lost = true;
    typedEnd = undefined;
    summaries.clear();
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
      isHomeOlder: false,
      waitingChanges: [],
      refusedChanges: [],
      markedChangeIds: new Set(),
      serverWaiting: false,
    },
    listeners: new Set(),
  };
  stores.set(bridge, store);
  // Home is back, and no read begun since then has been answered: an edit made
  // while away may show up only now, and is marked as if still away.
  let catchingUp = false;
  const update = (change: Partial<QuietState>) => {
    const next = { ...store.state, ...change };
    next.markedChangeIds = markedAfter(
      next.markedChangeIds,
      catchingUp ? "away" : next.reach,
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
    const fresh = catchingUp;
    const done = () => {
      reading = false;
      if (fresh) catchingUp = false;
      if (!stale) return;
      stale = false;
      read();
    };
    request("device_copy.sync_state_read", {}).then(done, done);
  };
  const reached = (reach: Reach, isHomeOlder = false) => {
    if (store.state.reach === reach) {
      if (store.state.isHomeOlder !== isHomeOlder) update({ isHomeOlder });
      return;
    }
    catchingUp = reach === "home" && store.state.reach === "away";
    update({ reach, isHomeOlder });
    read();
  };
  bridge.on("device_copy.sync_state", (body) =>
    update({
      copyUpToDateAt: body.copy_up_to_date_at,
      waitingChanges: body.waiting_changes,
      refusedChanges: body.refused_changes,
    }),
  );
  bridge.on("device_copy.sync_state_changed", () => read());
  bridge.on("session.welcome", (body) => {
    if (body.device !== undefined) reached("home");
  });
  bridge.on("signin.granted", () => reached("home"));
  bridge.on("session.connect_failed", ({ failure }) =>
    reached("away", failure === "older_server"),
  );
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
