import type { DeliveryId } from "@heem/bridge";

/** Where the list is kept in the page's storage. */
const STORAGE_KEY = "heem.notifications.shown-deliveries";

export type ShownDeliveries = {
  /**
   * Marks a delivery as shown. True the first time, false for a delivery
   * the server sent again because its confirmation was lost.
   */
  firstTime(deliveryId: DeliveryId): boolean;
  /**
   * The server saved the receipts of these deliveries and never sends them
   * again: they are forgotten.
   */
  forget(deliveryIds: readonly DeliveryId[]): void;
};

/**
 * The deliveries that made a card, kept across a restart of the app, so a
 * delivery the server sends again opens no second card. A delivery id is made
 * by the server for each real delivery: a new ring of the same notification
 * has a new one. A change of a notification is not a delivery and is not kept
 * here.
 *
 * A delivery is kept until the server says its receipt is saved
 * (`notifications.confirmed`), however long that takes: there is no fixed
 * number. Forgotten, it still counts as shown while the page runs, for the
 * messages the page itself hands out again.
 */
export function createShownDeliveries(
  storage: Pick<Storage, "getItem" | "setItem"> | undefined = pageStorage(),
): ShownDeliveries {
  let shown = read(storage);
  const confirmed = new Set<DeliveryId>();
  const write = () => {
    try {
      storage?.setItem(STORAGE_KEY, JSON.stringify(shown));
    } catch {
      // Full or refused: remembered until the app closes.
    }
  };
  return {
    firstTime(deliveryId) {
      if (confirmed.has(deliveryId) || shown.includes(deliveryId)) return false;
      shown = [...shown, deliveryId];
      write();
      return true;
    },
    forget(deliveryIds) {
      for (const id of deliveryIds) confirmed.add(id);
      const kept = shown.filter((id) => !deliveryIds.includes(id));
      if (kept.length === shown.length) return;
      shown = kept;
      write();
    },
  };
}

function pageStorage(): Storage | undefined {
  try {
    return globalThis.localStorage;
  } catch {
    return undefined;
  }
}

function read(
  storage: Pick<Storage, "getItem"> | undefined,
): readonly DeliveryId[] {
  try {
    const kept: unknown = JSON.parse(storage?.getItem(STORAGE_KEY) ?? "[]");
    return Array.isArray(kept)
      ? kept.filter((id): id is DeliveryId => typeof id === "string")
      : [];
  } catch {
    return [];
  }
}
