import type { Notification } from "@heem/bridge";

/** The source name of a new email's notification. */
const emailSource = "email";
/** The title of a row at the least level, and of a household mailbox's. */
const leastTitle = "New email";

/**
 * Whether a row is a new email's that opens its email and has buttons. A "New
 * email" row, and one a household device got without its words, does not.
 */
export function opensEmail(notification: Notification): boolean {
  return (
    notification.source_name === emailSource &&
    notification.title !== "" &&
    notification.title !== leastTitle
  );
}
