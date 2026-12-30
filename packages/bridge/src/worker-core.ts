// What the workers share: they load the core as WebAssembly and pass text through.
import type { Recorded } from "./core-sound";

/** What a worker posts to its page: a message of the core, or a notice of its own. */
export type WorkerPost =
  | string
  | { failed: string; error: string }
  | { tabStorage: string }
  | { openFailed: WorkerFailure }
  | { cleared: true }
  | { clearFailed: WorkerFailure }
  | CoreNotice;

/** A failure of the saved copy, with its `DeviceCopySaveFailure` as reason. */
export interface WorkerFailure {
  reason: string;
  /** The same in words, for a log. */
  message: string;
}

/** What the core of the web app tells beside the messages of the bridge. */
export type CoreNotice =
  | { startAgain: true }
  | { startAgainFailed: { reason: string } }
  | { ownRemoval: string }
  | { recorded: Recorded };

/** The core, as far as a worker uses it. */
interface RunningCore {
  send(text: string): Promise<void>;
  /** What the page sends that is no text. Only the web app's core has it. */
  onRequest?(request: object): void;
}

// Only the worker globals used here.
const scope = self as unknown as {
  postMessage(message: WorkerPost): void;
  addEventListener(
    type: "message",
    listener: (event: MessageEvent) => void,
  ): void;
};

export function postToPage(message: WorkerPost) {
  scope.postMessage(message);
}

/**
 * Run a core in this worker. It is opened once the wasm is loaded and the
 * page's first message, `{ init: ... }`, is in. `open` gets what is in `init`.
 * When it gives no core, the worker has done all it was asked for.
 */
export function runCore(
  loadWasm: () => Promise<unknown>,
  open: (
    init: unknown,
  ) => RunningCore | undefined | Promise<RunningCore | undefined>,
) {
  let core: RunningCore | undefined;
  // What arrives before the core exists waits here, in order.
  let queue: (string | object)[] | undefined = [];
  // Set when the start failed: nothing is queued or forwarded any more.
  let failed = false;

  const forward = (message: string | object) => {
    if (typeof message !== "string") {
      core?.onRequest?.(message);
      return;
    }
    core?.send(message).catch((error) => {
      console.error("bridge worker: send failed", error);
      // Tell the page which message failed, so it can reject the request.
      postToPage({ failed: message, error: String(error) });
    });
  };

  const firstMessage = new Promise<unknown>((resolve) => {
    scope.addEventListener("message", (event) => {
      if (failed) return;
      const data: unknown = event.data;
      const isObject = typeof data === "object" && data !== null;
      if (isObject && "init" in data) resolve(data.init);
      else if (typeof data === "string" || isObject) {
        if (queue) queue.push(data);
        else forward(data);
      }
    });
  });

  Promise.all([firstMessage, loadWasm()])
    .then(async ([init]) => {
      core = await open(init);
      const waiting = queue ?? [];
      queue = undefined;
      for (const message of waiting) forward(message);
    })
    .catch((error) => {
      failed = true;
      queue = undefined;
      // Throw outside the promise: it becomes the worker's `error` event,
      // which the page side turns into a failed bridge.
      setTimeout(() => {
        throw error;
      });
    });
}
