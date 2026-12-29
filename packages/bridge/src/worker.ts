import { type Bridge, createBridge } from "./bridge";
import type { DeliveryId, Envelope } from "./types/protocol";
import { workerTransport } from "./worker-transport";

/** Where the tab keeps the text of the admin panel's core. */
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
 * Page side of the admin panel's bridge. The core runs in `worker`, made from
 * `worker-entry`, and text goes both ways with `postMessage`.
 * The page holds the tab's sessionStorage for the core, which cannot reach it:
 * the first message to the worker is `{ init: { tabStorage } }`, and the worker
 * posts `{ tabStorage: text }` after every change.
 */
export function createWorkerBridge(worker: Worker): Bridge {
  const transport = workerTransport(
    worker,
    { tabStorage: readTab() },
    (notice) => {
      if (typeof notice.tabStorage === "string") {
        writeTab(notice.tabStorage);
      }
    },
    (text) => {
      const deliveryId = notificationDeliveryId(text);
      if (deliveryId !== undefined) {
        bridge.send("notifications.received", { delivery_ids: [deliveryId] });
      }
    },
  );
  // Messages arrive only after `createBridge` returned, so `bridge` is set.
  const bridge: Bridge = createBridge(transport);
  return bridge;
}

const NOTIFICATION_TYPES: readonly string[] = [
  "notifications.delivered",
  "notifications.changed",
  "notifications.removed",
];

/**
 * The delivery id of a delivery, change or removal of a notification, for
 * its receipt. The admin panel keeps no copy of the notifications: once the page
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
