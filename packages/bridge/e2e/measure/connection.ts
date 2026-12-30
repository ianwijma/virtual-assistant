// A connection to the server without a browser, for the measurements. Run with
// Bun, whose WebSocket takes the server's own certificate.
import type { Envelope } from "../../src/types/protocol";

export const sleep = (ms: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, ms));

const ANSWER_WAIT_MS = 60_000;

export class Connection {
  private lastId = 0;
  private readonly listeners = new Set<(envelope: Envelope) => void>();
  /** Called with each frame of speech. */
  onSpeech: (samples: number) => void = () => {};
  /** Why it is of no use any more. */
  closedBecause: string | undefined;

  private constructor(private readonly socket: WebSocket) {
    socket.binaryType = "arraybuffer";
    socket.onmessage = ({ data }) => {
      if (typeof data !== "string") {
        this.onSpeech((data as ArrayBuffer).byteLength / 2);
        return;
      }
      const envelope: Envelope = JSON.parse(data);
      for (const listener of this.listeners) listener(envelope);
    };
    socket.onclose = ({ code }) => {
      this.closedBecause ??= `the server closed the connection (${code})`;
    };
  }

  static async open(port: number): Promise<Connection> {
    // The second argument is Bun's own.
    const socket = new WebSocket(`wss://localhost:${port}/connection`, {
      tls: { rejectUnauthorized: false },
    } as unknown as string[]);
    await new Promise<void>((resolve, reject) => {
      socket.onopen = () => resolve();
      socket.onerror = () => reject(new Error("the server cannot be reached"));
    });
    return new Connection(socket);
  }

  listen(listener: (envelope: Envelope) => void) {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  }

  send(type: string, body: object) {
    const id = ++this.lastId;
    this.socket.send(JSON.stringify({ type, id, body }));
    return id;
  }

  sendSound(frame: Uint8Array<ArrayBuffer>) {
    this.socket.send(frame);
  }

  /** What the socket could not hand to the system yet. */
  get waitingBytes() {
    return this.socket.bufferedAmount;
  }

  /** The next message that fits. */
  async next(
    fits: (envelope: Envelope) => boolean,
    what: string,
    waitMs = ANSWER_WAIT_MS,
  ): Promise<Envelope> {
    let found: Envelope | undefined;
    const stop = this.listen((envelope) => {
      if (!found && fits(envelope)) found = envelope;
    });
    try {
      const end = Date.now() + waitMs;
      while (!found) {
        if (this.closedBecause) {
          throw new Error(`${what}: ${this.closedBecause}`);
        }
        if (Date.now() > end) throw new Error(`${what}: no answer`);
        await sleep(20);
      }
      return found;
    } finally {
      stop();
    }
  }

  /** Send a message and give the body of its answer, which must be an `answer`. */
  async ask<Body>(type: string, body: object, answer: string): Promise<Body> {
    const id = this.lastId + 1;
    const answered = this.next(({ re }) => re === id, type);
    this.send(type, body);
    const envelope = await answered;
    if (envelope.type !== answer) {
      throw new Error(
        `${type} was answered by ${envelope.type}, not by ${answer}: ${JSON.stringify(envelope.body)}`,
      );
    }
    return envelope.body as Body;
  }

  /** The same, again and again until the server is ready for it. */
  async askUntil<Body>(
    type: string,
    body: object,
    answer: string,
    waitMs: number,
  ): Promise<Body> {
    const end = Date.now() + waitMs;
    for (;;) {
      try {
        return await this.ask<Body>(type, body, answer);
      } catch (error) {
        if (this.closedBecause || Date.now() > end) throw error;
        await sleep(2000);
      }
    }
  }

  close() {
    this.closedBecause ??= "it was closed here";
    this.socket.close();
  }
}
