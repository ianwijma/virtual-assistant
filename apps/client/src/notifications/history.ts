import type { Notification, NotificationId } from "@heem/bridge";

export type NotificationHistory = {
  /** Adds a delivered notification, or replaces one with the same id. */
  add(notification: Notification): void;
  /** Replaces a notification kept, where it is. An unseen one is added. */
  update(notification: Notification): void;
  /** Forgets a notification that is gone. */
  remove(id: NotificationId): void;
  /** Whether a notification with this id is kept. */
  has(id: NotificationId): boolean;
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
  const changed = () => {
    for (const listener of [...listeners]) listener();
  };
  return {
    update(notification) {
      if (
        kept.some((n) => n.notification_id === notification.notification_id)
      ) {
        kept = kept.map((n) =>
          n.notification_id === notification.notification_id ? notification : n,
        );
      } else {
        // A change for an unseen id (missed while offline) goes in by its
        // arrival time, so the newest stays first.
        const at = kept.findIndex(
          (n) => n.arrived_at < notification.arrived_at,
        );
        const index = at === -1 ? kept.length : at;
        kept = [...kept.slice(0, index), notification, ...kept.slice(index)];
      }
      changed();
    },
    remove(id) {
      if (!kept.some((n) => n.notification_id === id)) return;
      kept = kept.filter((n) => n.notification_id !== id);
      changed();
    },
    add(notification) {
      kept = [
        notification,
        ...kept.filter(
          (n) => n.notification_id !== notification.notification_id,
        ),
      ];
      for (const listener of [...listeners]) listener();
    },
    has: (id) => kept.some((n) => n.notification_id === id),
    all: () => kept,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
