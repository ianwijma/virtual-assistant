import type { Notification } from "@heem/bridge";

/** The source name of a new email's notification. */
const emailSource = "email";
/** The title of a row at the least level, and of a household mailbox's. */
const leastTitle = "New email";

/** A new email's row with its words: a household device may get it without. */
function isEmailRow(notification: Notification): boolean {
  return notification.source_name === emailSource && notification.title !== "";
}

/**
 * Whether a touch on the row opens its email on this device. A household
 * mailbox's row does, for every person; a person's own "New email" row does
 * not; a household device, which has no person, opens none.
 */
export function opensEmail(
  notification: Notification,
  personId: string,
): boolean {
  return (
    personId !== "" &&
    isEmailRow(notification) &&
    (notification.title !== leastTitle ||
      notification.owner.type === "household")
  );
}

/** Whether the row has Reply: never a "New email" row. */
export function hasEmailButtons(
  notification: Notification,
  personId: string,
): boolean {
  return (
    opensEmail(notification, personId) && notification.title !== leastTitle
  );
}
