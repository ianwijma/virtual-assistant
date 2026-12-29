import type { Bridge } from "@heem/bridge";

/**
 * The key of the feedback report a notification is about. The server is asked,
 * as Android may have ended the app since the notification came. It answers only
 * an admin. Undefined for any other notification, and for anyone else.
 */
export async function reportOfNotification(
  bridge: Bridge,
  notificationId: string,
): Promise<string | undefined> {
  const answer = await bridge.request("feedback.find_report", {
    notification_id: notificationId,
  });
  return answer.type === "feedback.report_found"
    ? (answer.body as { report_key?: string }).report_key
    : undefined;
}
