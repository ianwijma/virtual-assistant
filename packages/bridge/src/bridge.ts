import type { Envelope, MessageId, Messages } from "./types/protocol";

export interface Bridge {
  /** Send a message to the core. Gives the id it was sent with. */
  send<T extends keyof Messages>(
    type: T,
    body: Messages[T],
    options?: { re?: MessageId },
  ): MessageId;
  /** Send, and wait for the first message that answers it (`re` equal to its id). */
  request<T extends keyof Messages>(
    type: T,
    body: Messages[T],
  ): Promise<Envelope>;
  /** Every message from the core. Gives a function that stops it. */
  subscribe(listener: (envelope: Envelope) => void): () => void;
  /** Messages of one type. */
  on<T extends keyof Messages>(
    type: T,
    listener: (body: Messages[T], envelope: Envelope) => void,
  ): () => void;
  /** Stop: drop the listeners and free the transport. */
  close(): void;
}

/** What an adapter fills in: JSON text out, JSON text in. */
export interface Transport {
  post(text: string): void | Promise<void>;
  /**
   * Called once by the bridge. The adapter calls `receive` with every text
   * from the core, `fail` when the transport is dead for good, and `rejected`
   * when the other side refused one posted text.
   */
  start(
    receive: (text: string) => void,
    fail: (error: unknown) => void,
    rejected: (text: string, error: unknown) => void,
  ): void;
  close(): void;
}

const MAX_ID = 4294967295;
// The most envelopes kept while no listener takes them.
const MAX_EARLY = 1000;

interface Pending {
  resolve(envelope: Envelope): void;
  reject(error: unknown): void;
}

function isId(value: unknown): boolean {
  return (
    Number.isInteger(value) &&
    (value as number) >= 0 &&
    (value as number) <= MAX_ID
  );
}

function parseEnvelope(text: string): Envelope | undefined {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return undefined;
  }
  if (typeof value !== "object" || value === null) return undefined;
  const v = value as Record<string, unknown>;
  if (typeof v.type !== "string" || !isId(v.id)) return undefined;
  if (v.re !== undefined && !isId(v.re)) return undefined;
  if (v.body === undefined) return undefined;
  return value as Envelope;
}

/** Where a bridge keeps the last id it gave out, so a new one can go on from it. */
export interface IdStore {
  load(): number | undefined;
  save(id: number): void;
}

export function createBridge(transport: Transport, ids?: IdStore): Bridge {
  const listeners = new Set<(envelope: Envelope) => void>();
  const pending = new Map<number, Pending>();
  // Go on from a stored id, so an answer to an earlier bridge of this page
  // can never answer a request of this one.
  const stored = ids?.load();
  let lastId = stored !== undefined && isId(stored) ? stored : 0;
  // Envelopes no listener has taken yet, in order. Kept until the first
  // `subscribe` listener; an `on` listener takes those of its type.
  let early: Envelope[] | undefined = [];
  // How many `on` listeners each type has.
  const onTypes = new Map<string, number>();
  // Set once the bridge is closed or the transport failed.
  let dead: { error: unknown } | undefined;

  const rejectAll = (error: unknown) => {
    const all = [...pending.values()];
    pending.clear();
    for (const p of all) p.reject(error);
  };

  const fail = (error: unknown) => {
    if (dead) return;
    dead = { error };
    console.error("bridge: transport failed", error);
    rejectAll(error);
  };

  const receive = (text: string) => {
    const envelope = parseEnvelope(text);
    if (!envelope) {
      console.warn("bridge: ignored text that is not an envelope");
      return;
    }
    let answered = false;
    if (envelope.re !== undefined) {
      const p = pending.get(envelope.re);
      if (p) {
        pending.delete(envelope.re);
        p.resolve(envelope);
        answered = true;
      }
    }
    // Until a `subscribe` listener exists, keep what no `on` listener takes.
    // A reply that settled a request is not kept: the caller has it.
    if (early && !answered && !onTypes.get(envelope.type)) {
      early.push(envelope);
      if (early.length > MAX_EARLY) early.shift();
    }
    deliver(envelope, [...listeners]);
  };

  const deliver = (
    envelope: Envelope,
    to: Iterable<(envelope: Envelope) => void>,
  ) => {
    for (const listener of to) {
      try {
        listener(envelope);
      } catch (error) {
        console.error("bridge: a listener threw", error);
      }
    }
  };

  const subscribe = (listener: (envelope: Envelope) => void) => {
    listeners.add(listener);
    if (early) {
      const held = early;
      early = undefined;
      for (const envelope of held) deliver(envelope, [listener]);
    }
    return () => {
      listeners.delete(listener);
    };
  };

  const nextId = () => {
    lastId = lastId >= MAX_ID ? 1 : lastId + 1;
    ids?.save(lastId);
    return lastId;
  };

  // Post one envelope. `onFail` hears about a post that throws or rejects.
  const post = (envelope: Envelope, onFail: (error: unknown) => void) => {
    try {
      Promise.resolve(transport.post(JSON.stringify(envelope))).catch(onFail);
    } catch (error) {
      onFail(error);
    }
  };

  const send: Bridge["send"] = (type, body, options) => {
    const id = nextId();
    if (dead) {
      console.error("bridge: send after the bridge ended", dead.error);
      return id;
    }
    const envelope: Envelope = { type, id, body };
    if (options?.re !== undefined) envelope.re = options.re;
    post(envelope, (error) => console.error("bridge: post failed", error));
    return id;
  };

  // The other side refused a posted text: reject the request with its id.
  const rejected = (text: string, error: unknown) => {
    const id = (() => {
      try {
        return (JSON.parse(text) as { id?: unknown }).id;
      } catch {
        return undefined;
      }
    })();
    if (typeof id !== "number") return;
    const p = pending.get(id);
    if (!p) return;
    pending.delete(id);
    p.reject(error);
  };

  transport.start(receive, fail, rejected);

  return {
    send,
    request(type, body) {
      if (dead) return Promise.reject(dead.error);
      return new Promise<Envelope>((resolve, reject) => {
        const id = nextId();
        // Register first, so no answer is missed.
        pending.set(id, { resolve, reject });
        post({ type, id, body }, (error) => {
          pending.delete(id);
          reject(error);
        });
      });
    },
    subscribe,
    on(type, listener) {
      const typed = (envelope: Envelope) => {
        if (envelope.type === type) listener(envelope.body as never, envelope);
      };
      listeners.add(typed);
      onTypes.set(type, (onTypes.get(type) ?? 0) + 1);
      if (early) {
        // Hand over what was kept of this type, and leave the rest waiting.
        const held = early.filter((envelope) => envelope.type === type);
        early = early.filter((envelope) => envelope.type !== type);
        for (const envelope of held) deliver(envelope, [typed]);
      }
      return () => {
        if (!listeners.delete(typed)) return;
        onTypes.set(type, (onTypes.get(type) ?? 1) - 1);
      };
    },
    close() {
      if (!dead) dead = { error: new Error("bridge closed") };
      rejectAll(dead.error);
      listeners.clear();
      early = undefined;
      transport.close();
    },
  };
}
