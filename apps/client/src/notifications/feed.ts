import type {
  Bridge,
  NotificationChanged,
  NotificationDelivered,
  NotificationRemoved,
  NotificationsConfirmed,
} from "@heem/bridge";

/** Where notifications come from. Each method returns the way to stop. */
export interface NotificationFeed {
  /** Calls the handler for each delivery. */
  onDelivered(handler: (delivered: NotificationDelivered) => void): () => void;
  /** Calls the handler when a notification is now different. */
  onChanged(handler: (changed: NotificationChanged) => void): () => void;
  /** Calls the handler when a notification is gone. */
  onRemoved(handler: (removed: NotificationRemoved) => void): () => void;
  /** Calls the handler when the server saved receipts of this device. */
  onConfirmed(handler: (confirmed: NotificationsConfirmed) => void): () => void;
}

/** The feed of the real bridge. */
export function bridgeNotificationFeed(bridge: Bridge): NotificationFeed {
  return {
    onDelivered(handler) {
      return bridge.on("notifications.delivered", (body) => handler(body));
    },
    onChanged(handler) {
      return bridge.on("notifications.changed", (body) => handler(body));
    },
    onRemoved(handler) {
      return bridge.on("notifications.removed", (body) => handler(body));
    },
    onConfirmed(handler) {
      return bridge.on("notifications.confirmed", (body) => handler(body));
    },
  };
}
