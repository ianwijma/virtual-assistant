// One subscription to the bridge's notification messages, shared by the card
// shelf and the Overview list. The bridge hands a message that arrives before
// any listener to the first listener of its type only, so two readers cannot
// each take it from the bridge. The hub takes it once, at start, keeps the
// messages in order and replays them to each reader that joins.

import type { Bridge, Envelope, Messages } from "@heem/bridge";
import type { NotificationFeed } from "./notifications";

const TYPES = [
  "notifications.delivered",
  "notifications.changed",
  "notifications.removed",
  "notifications.confirmed",
] as const;
type NotificationType = (typeof TYPES)[number];

function isNotificationType(type: string): type is NotificationType {
  return (TYPES as readonly string[]).includes(type);
}

type Held = { type: NotificationType; body: unknown; envelope: Envelope };

export type NotificationHub = {
  /** The shelf's feed. */
  feed: NotificationFeed;
  /** The bridge, with the notification messages read from the hub. */
  bridge: Bridge;
};

/** The most notifications a page keeps that keeps only the newest state. */
const MOST_KEPT = 200;

/** The notification a message is about, by its id. */
function idOf({ type, body }: Held): string | undefined {
  return type === "notifications.removed"
    ? (body as Messages["notifications.removed"]).notification_id
    : (body as Messages["notifications.changed"]).notification?.notification_id;
}

export function createNotificationHub(
  bridge: Bridge,
  {
    newestOnly = false,
    appSendsReceipts = false,
  }: {
    /**
     * Keep only the newest state of each notification, and not all of them:
     * for a page that has no list of them and lives as long as the app.
     */
    newestOnly?: boolean;
    /** The app around the page sends the receipts, so the feed sends none. */
    appSendsReceipts?: boolean;
  } = {},
): NotificationHub {
  const held: Held[] = [];
  /** Drops what the newest message, the last one, made old. */
  const forgetOlder = () => {
    const newest = held.at(-1);
    if (!newest) return;
    const id = idOf(newest);
    const older = held.findIndex(
      (message) => message !== newest && idOf(message) === id,
    );
    if (older >= 0) held.splice(older, 1);
    // One that is gone needs no word any more: no card here was drawn from it.
    if (newest.type === "notifications.removed") held.pop();
    if (held.length > MOST_KEPT) held.shift();
  };
  const readers = new Set<(message: Held) => void>();
  for (const type of TYPES)
    bridge.on(type, (body, envelope) => {
      const message = { type, body, envelope };
      if (type === "notifications.confirmed") {
        // Handled by the readers there are, then dropped: the server never
        // sends these deliveries again, so a reader that joins later needs
        // no confirmation. Their deliveries are handed out again only as a
        // change, so no reader takes one for new.
        for (const reader of [...readers]) reader(message);
        settle(body as Messages["notifications.confirmed"]);
        return;
      }
      held.push(message);
      if (newestOnly) forgetOlder();
      for (const reader of [...readers]) reader(message);
    });

  function settle({ delivery_ids }: Messages["notifications.confirmed"]) {
    held.forEach((message, at) => {
      if (message.type !== "notifications.delivered") return;
      const { notification, delivery_id } =
        message.body as Messages["notifications.delivered"];
      if (!delivery_ids.includes(delivery_id)) return;
      const changed: Messages["notifications.changed"] = {
        notification,
        delivery_id,
      };
      held[at] = { ...message, type: "notifications.changed", body: changed };
    });
  }

  function join<T extends NotificationType>(
    type: T,
    listener: (body: Messages[T], envelope: Envelope) => void,
  ): () => void {
    const reader = (message: Held) => {
      if (message.type === type)
        listener(message.body as Messages[T], message.envelope);
    };
    for (const message of [...held]) reader(message);
    readers.add(reader);
    return () => {
      readers.delete(reader);
    };
  }

  return {
    feed: {
      onDelivered: (handler) => join("notifications.delivered", handler),
      onChanged: (handler) => join("notifications.changed", handler),
      onRemoved: (handler) => join("notifications.removed", handler),
      onConfirmed: (handler) => join("notifications.confirmed", handler),
      onConnected: (handler) => bridge.on("session.welcome", () => handler()),
      sendReceived: (deliveryIds) => {
        // In the app the native side sends the receipts again, only of what
        // the device's own list wrote: one it could not write stays
        // unconfirmed, so the server sends it again and the list takes it.
        // The page shows deliveries the list may lack, so it sends none.
        if (appSendsReceipts) return;
        bridge.send("notifications.received", {
          delivery_ids: [...deliveryIds],
        });
      },
    },
    bridge: {
      ...bridge,
      on(type, listener) {
        if (isNotificationType(type))
          return join(type, listener as never) as () => void;
        return bridge.on(type, listener);
      },
    },
  };
}
