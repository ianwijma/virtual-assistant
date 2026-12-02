import { type Bridge, createBridge } from "./bridge";

/** Page side of the browser bridge. Text goes both ways with `postMessage`. */
export function createWorkerBridge(worker: Worker): Bridge {
  let onMessage: ((event: MessageEvent) => void) | undefined;
  let onBroken: ((event: Event) => void) | undefined;
  return createBridge({
    start(receive, fail, rejected) {
      onMessage = (event) => {
        const data: unknown = event.data;
        if (typeof data === "string") receive(data);
        else if (
          typeof data === "object" &&
          data !== null &&
          typeof (data as { failed?: unknown }).failed === "string"
        ) {
          // The core refused one send: `{ failed: text, error }`.
          rejected(
            (data as { failed: string }).failed,
            new Error((data as { error?: string }).error ?? "send failed"),
          );
        }
      };
      // An uncaught error in the worker (also a failed start) kills the bridge.
      onBroken = (event) => fail(event);
      worker.addEventListener("message", onMessage);
      worker.addEventListener("error", onBroken);
      worker.addEventListener("messageerror", onBroken);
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
  });
}
