import { type Bridge, createBridge } from "./bridge";

/** Page side of the browser bridge. Text goes both ways with `postMessage`. */
export function createWorkerBridge(worker: Worker): Bridge {
  let onMessage: ((event: MessageEvent) => void) | undefined;
  return createBridge({
    start(receive) {
      onMessage = (event) => {
        if (typeof event.data === "string") receive(event.data);
      };
      worker.addEventListener("message", onMessage);
    },
    post(text) {
      worker.postMessage(text);
    },
    close() {
      if (onMessage) worker.removeEventListener("message", onMessage);
      worker.terminate();
    },
  });
}
