import type {
  DeliveryId,
  Notification,
  NotificationChanged,
  NotificationDelivered,
  NotificationId,
  NotificationRemoved,
} from "@heem/bridge";
import type { NotificationFeed } from "./feed";

export type FakeNotificationFeed = NotificationFeed & {
  /**
   * Delivers a notification to every listener, as the server would. Each
   * call is a new delivery, unless `deliveryId` repeats one (a resend).
   */
  deliver(
    notification: Notification,
    arrival?: NotificationDelivered["arrival"],
    deliveryId?: DeliveryId,
  ): void;
  /** Tells every listener the notification is now different. */
  change(notification: Notification): void;
  /** Tells every listener the notification is gone. */
  remove(id: NotificationId): void;
};

function listeners<T>() {
  const handlers = new Set<(body: T) => void>();
  return {
    add(handler: (body: T) => void) {
      handlers.add(handler);
      return () => {
        handlers.delete(handler);
      };
    },
    send(body: T) {
      for (const handler of [...handlers]) handler(body);
    },
  };
}

let fakeDeliveries = 0;

/** A feed for the mock and the tests. Dev only. */
export function fakeNotificationFeed(): FakeNotificationFeed {
  const delivered = listeners<NotificationDelivered>();
  const changed = listeners<NotificationChanged>();
  const removed = listeners<NotificationRemoved>();
  return {
    onDelivered: delivered.add,
    onChanged: changed.add,
    onRemoved: removed.add,
    // The fake keeps no receipts.
    onConfirmed: () => () => {},
    onConnected: () => () => {},
    sendReceived: () => {},
    deliver(notification, arrival = "silent", deliveryId) {
      fakeDeliveries += 1;
      const delivery_id = deliveryId ?? `fake-delivery-${fakeDeliveries}`;
      delivered.send({ notification, delivery_id, arrival, owner_only: false });
    },
    change(notification) {
      fakeDeliveries += 1;
      changed.send({
        notification,
        delivery_id: `fake-delivery-${fakeDeliveries}`,
      });
    },
    remove(id) {
      fakeDeliveries += 1;
      removed.send({
        notification_id: id,
        delivery_id: `fake-delivery-${fakeDeliveries}`,
      });
    },
  };
}

/** A plain notification, for the mock. */
export const sampleReminder: Notification = {
  notification_id: "sample-reminder",
  owner: { type: "household" },
  kind: "reminder",
  source_name: "Reminder",
  title: "Bin day is tomorrow",
  body: "Put the bins out before 08:00",
  arrived_at: Date.now(),
  section: "needs_attention",
  needs_answer: false,
  seen_by: [],
  waiting_for_source: false,
};

/** A notification that stays until answered, for the mock. */
export const sampleQuestion: Notification = {
  notification_id: "sample-question",
  owner: { type: "household" },
  kind: "question",
  source_name: "Assistant",
  title: "Add milk to the shopping list?",
  body: "Asked while you were cooking",
  arrived_at: Date.now(),
  section: "needs_attention",
  needs_answer: true,
  seen_by: [],
  waiting_for_source: false,
};

/** A timer being worked on, for the mock. */
export const sampleTimer: Notification = {
  notification_id: "sample-timer",
  owner: { type: "household" },
  kind: "timer",
  source_name: "Timer",
  title: "Pasta",
  body: "Ends at 18:40",
  arrived_at: Date.now(),
  section: "being_worked_on",
  needs_answer: false,
  seen_by: [],
  waiting_for_source: false,
};
