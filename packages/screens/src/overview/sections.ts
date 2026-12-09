import type { Messages, Notification } from "@heem/bridge";

/** One day of the Settled section, with its word. */
export type SettledDay = {
  dayLabel: string;
  notifications: Notification[];
};

/** The Overview's three sections. */
export type NotificationSections = {
  needsAttention: Notification[];
  beingWorkedOn: Notification[];
  settled: SettledDay[];
};

const dayLength = 24 * 60 * 60 * 1000;

function startOfDay(timestamp: number): number {
  const date = new Date(timestamp);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

/** "Today", "Yesterday", then the date, such as "Friday 27 November". */
export function settledDayLabel(arrivedAt: number, now: number): string {
  const days = Math.round(
    (startOfDay(now) - startOfDay(arrivedAt)) / dayLength,
  );
  if (days === 0) return "Today";
  if (days === 1) return "Yesterday";
  return new Date(arrivedAt).toLocaleDateString("en-GB", {
    weekday: "long",
    day: "numeric",
    month: "long",
  });
}

/** Whether a notification is hidden until later. */
export function isSnoozed(notification: Notification, now: number): boolean {
  return (
    notification.snoozed_until !== undefined && notification.snoozed_until > now
  );
}

// Within a section: a question that needs an answer first, then the newest.
function byAttention(first: Notification, second: Notification): number {
  if (first.needs_answer !== second.needs_answer) {
    return first.needs_answer ? -1 : 1;
  }
  return second.arrived_at - first.arrived_at;
}

/** How many notifications need the person: the chip "N need you". */
export function needYouCount(notifications: Notification[]): number {
  return notifications.filter((entry) => entry.section === "needs_attention")
    .length;
}

/**
 * Sort the notifications into the three sections. A snoozed one waits in
 * Being worked on until its time. Settled is grouped by day, newest first.
 */
export function sortIntoSections(
  notifications: Notification[],
  now: number,
): NotificationSections {
  const needsAttention: Notification[] = [];
  const beingWorkedOn: Notification[] = [];
  const settled: Notification[] = [];
  for (const notification of notifications) {
    if (isSnoozed(notification, now)) beingWorkedOn.push(notification);
    else if (notification.section === "needs_attention") {
      needsAttention.push(notification);
    } else if (notification.section === "being_worked_on") {
      beingWorkedOn.push(notification);
    } else settled.push(notification);
  }
  needsAttention.sort(byAttention);
  beingWorkedOn.sort(byAttention);
  settled.sort(byAttention);
  const days: SettledDay[] = [];
  for (const notification of settled) {
    const dayLabel = settledDayLabel(notification.arrived_at, now);
    const last = days[days.length - 1];
    if (last && last.dayLabel === dayLabel)
      last.notifications.push(notification);
    else days.push({ dayLabel, notifications: [notification] });
  }
  return { needsAttention, beingWorkedOn, settled: days };
}

/** The three messages that change the list, as they arrive. */
export type NotificationMessageType =
  | "notifications.delivered"
  | "notifications.changed"
  | "notifications.removed";

/** Apply one message to the list: add or replace by id, or remove. */
export function applyNotificationMessage<T extends NotificationMessageType>(
  list: Notification[],
  type: T,
  body: Messages[T],
): Notification[] {
  if (type === "notifications.removed") {
    const removed = body as Messages["notifications.removed"];
    return list.filter(
      (entry) => entry.notification_id !== removed.notification_id,
    );
  }
  const { notification } = body as Messages["notifications.delivered"];
  const at = list.findIndex(
    (entry) => entry.notification_id === notification.notification_id,
  );
  if (at < 0) return [...list, notification];
  const next = [...list];
  next[at] = notification;
  return next;
}
