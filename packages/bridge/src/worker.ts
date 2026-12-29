import { type Bridge, createBridge } from "./bridge";
import type { DeliveryId, Envelope } from "./types/protocol";

/** The pages of the server that run the core in the browser. */
export type BrowserPage = "admin_panel" | "web_app";

/**
 * Where each page keeps its own text. They share one address, so one tab that
 * goes from the one to the other must not take its sign-in along.
 */
const TAB_KEYS: Record<BrowserPage, string> = {
  admin_panel: "heem.tab",
  web_app: "heem.web-app.tab",
};

/** The text the tab kept for the core, or null (also when storage is blocked). */
function readTab(key: string): string | null {
  try {
    return sessionStorage.getItem(key);
  } catch {
    return null;
  }
}

function writeTab(key: string, text: string) {
  try {
    sessionStorage.setItem(key, text);
  } catch {
    // Storage is blocked: the core still works, it just forgets on reload.
  }
}

/**
 * Page side of the browser bridge. Text goes both ways with `postMessage`.
 * The page holds the tab's sessionStorage for the core, which cannot reach it:
 * the first message to the worker is `{ init: { tabStorage, page } }`, and the
 * worker posts `{ tabStorage: text }` after every change.
 */
export function createWorkerBridge(worker: Worker, page: BrowserPage): Bridge {
  const tabKey = TAB_KEYS[page];
  let onMessage: ((event: MessageEvent) => void) | undefined;
  let onBroken: ((event: Event) => void) | undefined;
  // Messages arrive only after `createBridge` returned, so `bridge` is set.
  const bridge: Bridge = createBridge({
    start(receive, fail, rejected) {
      onMessage = (event) => {
        const data: unknown = event.data;
        if (typeof data === "string") {
          receive(data);
          const deliveryId = notificationDeliveryId(data);
          if (deliveryId !== undefined) {
            bridge.send("notifications.received", {
              delivery_ids: [deliveryId],
            });
          }
        } else if (
          typeof data === "object" &&
          data !== null &&
          typeof (data as { tabStorage?: unknown }).tabStorage === "string"
        ) {
          writeTab(tabKey, (data as { tabStorage: string }).tabStorage);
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
      worker.postMessage({ init: { tabStorage: readTab(tabKey), page } });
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
  return bridge;
}

const NOTIFICATION_TYPES: readonly string[] = [
  "notifications.delivered",
  "notifications.changed",
  "notifications.removed",
];

/**
 * The delivery id of a delivery, change or removal of a notification, for
 * its receipt. A browser keeps no copy of the notifications: once the page
 * has the message it has taken it in, so it confirms at once, and the server
 * does not keep it for this device (decision 1718).
 */
function notificationDeliveryId(text: string): DeliveryId | undefined {
  if (!NOTIFICATION_TYPES.some((type) => text.includes(type))) return undefined;
  try {
    const envelope = JSON.parse(text) as Envelope;
    if (!NOTIFICATION_TYPES.includes(envelope.type)) return undefined;
    const deliveryId = (envelope.body as { delivery_id?: unknown }).delivery_id;
    return typeof deliveryId === "string" ? deliveryId : undefined;
  } catch {
    return undefined;
  }
}
