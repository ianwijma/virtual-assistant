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
  /** Called once by the bridge; the adapter calls `receive` with every text from the core. */
  start(receive: (text: string) => void): void;
  close(): void;
}

const MAX_ID = 4294967295;

function parseEnvelope(text: string): Envelope | undefined {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return undefined;
  }
  if (typeof value !== "object" || value === null) return undefined;
  const v = value as Record<string, unknown>;
  if (typeof v.type !== "string" || typeof v.id !== "number") return undefined;
  if (v.re !== undefined && typeof v.re !== "number") return undefined;
  return value as Envelope;
}

export function createBridge(transport: Transport): Bridge {
  const listeners = new Set<(envelope: Envelope) => void>();
  let lastId = 0;

  const receive = (text: string) => {
    const envelope = parseEnvelope(text);
    if (!envelope) {
      console.warn("bridge: ignored text that is not an envelope");
      return;
    }
    for (const listener of [...listeners]) listener(envelope);
  };

  const subscribe = (listener: (envelope: Envelope) => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };

  const send: Bridge["send"] = (type, body, options) => {
    lastId = lastId >= MAX_ID ? 1 : lastId + 1;
    const id = lastId;
    const envelope: Envelope = { type, id, body };
    if (options?.re !== undefined) envelope.re = options.re;
    try {
      Promise.resolve(transport.post(JSON.stringify(envelope))).catch(
        (error) => {
          console.error("bridge: post failed", error);
        },
      );
    } catch (error) {
      console.error("bridge: post failed", error);
    }
    return id;
  };

  transport.start(receive);

  return {
    send,
    request(type, body) {
      return new Promise<Envelope>((resolve) => {
        // The id this send will get; listen first, so no answer is missed.
        const id = lastId >= MAX_ID ? 1 : lastId + 1;
        const stop = subscribe((envelope) => {
          if (envelope.re === id) {
            stop();
            resolve(envelope);
          }
        });
        send(type, body);
      });
    },
    subscribe,
    on(type, listener) {
      return subscribe((envelope) => {
        if (envelope.type === type) listener(envelope.body as never, envelope);
      });
    },
    close() {
      listeners.clear();
      transport.close();
    },
  };
}
