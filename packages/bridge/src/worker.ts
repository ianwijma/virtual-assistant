import { type Bridge, createBridge } from "./bridge";

/** Page side of the browser bridge. Text goes both ways with `postMessage`. */
export function createWorkerBridge(worker: Worker): Bridge {
  let onMessage: ((event: MessageEvent) => void) | undefined;
  let onBroken: ((event: Event) => void) | undefined;
  return createBridge({
    start(receive, fail) {
      onMessage = (event) => {
        if (typeof event.data === "string") receive(event.data);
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
