import type { DeliveryId } from "@heem/bridge";

/** Where the list is kept in the page's storage. */
const STORAGE_KEY = "heem.notifications.shown-deliveries";

/** Deliveries remembered, the newest kept. */
export const MAX_SHOWN_DELIVERIES = 256;

export type ShownDeliveries = {
  /**
   * Marks a delivery as shown. True the first time, false for a delivery
   * the server sent again because its confirmation was lost.
   */
  firstTime(deliveryId: DeliveryId): boolean;
};

/**
 * The deliveries that made a card, kept across a restart of the app, so a
 * delivery the server sends again opens no second card. A delivery id is made
 * by the server for each real delivery: a new ring of the same notification
 * has a new one. A change of a notification is not a delivery and is not kept
 * here.
 */
export function createShownDeliveries(
  storage: Pick<Storage, "getItem" | "setItem"> | undefined = pageStorage(),
): ShownDeliveries {
  let shown = read(storage);
  return {
    firstTime(deliveryId) {
      const first = !shown.includes(deliveryId);
      // A delivery sent again moves to the newest, so it stays remembered
      // while the server may still send it.
      shown = [...shown.filter((id) => id !== deliveryId), deliveryId].slice(
        -MAX_SHOWN_DELIVERIES,
      );
      try {
        storage?.setItem(STORAGE_KEY, JSON.stringify(shown));
      } catch {
        // Full or refused: remembered until the app closes.
      }
      return first;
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
