import { type Bridge, createBridge } from "./bridge";

const TAB_KEY = "heem.tab";

/** The text the tab kept for the core, or null (also when storage is blocked). */
function readTab(): string | null {
  try {
    return sessionStorage.getItem(TAB_KEY);
  } catch {
    return null;
  }
}

function writeTab(text: string) {
  try {
    sessionStorage.setItem(TAB_KEY, text);
  } catch {
    // Storage is blocked: the core still works, it just forgets on reload.
  }
}

/**
 * Page side of the browser bridge. Text goes both ways with `postMessage`.
 * The page holds the tab's sessionStorage for the core, which cannot reach it:
 * the first message to the worker is `{ init: { tabStorage } }`, and the worker
 * posts `{ tabStorage: text }` after every change.
 */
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
          typeof (data as { tabStorage?: unknown }).tabStorage === "string"
        ) {
          writeTab((data as { tabStorage: string }).tabStorage);
        } else if (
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
      // Before any bridge text.
      worker.postMessage({ init: { tabStorage: readTab() } });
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
