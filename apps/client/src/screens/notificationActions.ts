import type { Bridge, NotificationAction, Section } from "@heem/bridge";

/** Acknowledge: only for a notification that needs no answer. */
export const acknowledgeAction: NotificationAction = { type: "acknowledge" };

/** Snooze until tomorrow morning: no `until`, the server chooses. */
export const snoozeAction: NotificationAction = { type: "snooze" };

/** Mark as settled: a move to the Settled section. */
export const settleAction: NotificationAction = {
  type: "move",
  section: "settled",
};

export function moveAction(section: Section): NotificationAction {
  return { type: "move", section };
}

/** Tell the core what the person did to a notification. Gives the message id. */
export function sendActed(
  bridge: Bridge,
  notificationId: string,
  action: NotificationAction,
) {
  return bridge.send("notifications.acted", {
    notification_id: notificationId,
    action,
  });
}
