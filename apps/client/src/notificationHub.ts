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

export function createNotificationHub(bridge: Bridge): NotificationHub {
  const held: Held[] = [];
  const readers = new Set<(message: Held) => void>();
  for (const type of TYPES)
    bridge.on(type, (body, envelope) => {
      const message = { type, body, envelope };
      held.push(message);
      for (const reader of [...readers]) reader(message);
    });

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
