import type { Bridge, Notification, NotificationDelivered } from "@heem/bridge";

/** Where delivered notifications come from. */
export interface NotificationFeed {
  /** Calls the handler for each delivery. Returns the way to stop. */
  onDelivered(handler: (delivered: NotificationDelivered) => void): () => void;
}

/** The feed of the real bridge. */
export function bridgeNotificationFeed(bridge: Bridge): NotificationFeed {
  return {
    onDelivered(handler) {
      return bridge.on("notifications.delivered", (body) => handler(body));
    },
  };
}

export type FakeNotificationFeed = NotificationFeed & {
  /** Delivers a notification to every listener, as the server would. */
  deliver(
    notification: Notification,
    arrival?: NotificationDelivered["arrival"],
  ): void;
};

/** A feed for the mock and the tests. */
export function fakeNotificationFeed(): FakeNotificationFeed {
  const handlers = new Set<(delivered: NotificationDelivered) => void>();
  return {
    onDelivered(handler) {
      handlers.add(handler);
      return () => {
        handlers.delete(handler);
      };
    },
    deliver(notification, arrival = "silent") {
      for (const handler of [...handlers]) {
        handler({ notification, arrival, owner_only: false });
      }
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
