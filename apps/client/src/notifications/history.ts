import type { Notification } from "@heem/bridge";

export type NotificationHistory = {
  /** Adds a delivered notification, or replaces one with the same id. */
  add(notification: Notification): void;
  /** Every notification delivered, the newest first. A new array on every change. */
  all(): readonly Notification[];
  subscribe(listener: () => void): () => void;
};

/**
 * Every delivered notification, for the Notifications list. Kept in memory
 * only and forgotten on restart: the server holds the real list.
 */
export function createNotificationHistory(): NotificationHistory {
  let kept: readonly Notification[] = [];
  const listeners = new Set<() => void>();
  return {
    add(notification) {
      kept = [
        notification,
        ...kept.filter(
          (n) => n.notification_id !== notification.notification_id,
        ),
      ];
      for (const listener of [...listeners]) listener();
    },
    all: () => kept,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
