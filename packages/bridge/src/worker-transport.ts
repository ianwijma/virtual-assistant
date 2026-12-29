import type { Transport } from "./bridge";

/**
 * The page side of a core in a worker. Text goes both ways with `postMessage`.
 * The first message to the worker is `{ init }`. `onNotice` gets what the
 * worker posts beside the core's messages, and `onText` each of those messages
 * after the bridge has it.
 */
export function workerTransport(
  worker: Worker,
  init: unknown,
  onNotice: (notice: Record<string, unknown>) => void,
  onText?: (text: string) => void,
): Transport {
  let onMessage: ((event: MessageEvent) => void) | undefined;
  let onBroken: ((event: Event) => void) | undefined;
  return {
    start(receive, fail, rejected) {
      onMessage = (event) => {
        const data: unknown = event.data;
        if (typeof data === "string") {
          receive(data);
          onText?.(data);
        } else if (typeof data === "object" && data !== null) {
          const notice = data as Record<string, unknown>;
          if (typeof notice.failed === "string") {
            // The core refused one send: `{ failed: text, error }`.
            const reason = notice.error as string | undefined;
            rejected(notice.failed, new Error(reason ?? "send failed"));
          } else {
            onNotice(notice);
          }
        }
      };
      // An uncaught error in the worker (also a failed start) kills the bridge.
      onBroken = (event) => fail(event);
      worker.addEventListener("message", onMessage);
      worker.addEventListener("error", onBroken);
      worker.addEventListener("messageerror", onBroken);
      // Before any bridge text.
      worker.postMessage({ init });
    },
    post(text) {
      worker.postMessage(text);
    },
    close() {
      if (onMessage) worker.removeEventListener("message", onMessage);
      if (onBroken) {
        worker.removeEventListener("error", onBroken);
        worker.removeEventListener("messageerror", onBroken);
      }
      worker.terminate();
    },
  };
}
