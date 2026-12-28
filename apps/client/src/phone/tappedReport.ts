import type { Bridge } from "@heem/bridge";

declare global {
  interface Window {
    /** Added by the Android shell (MainActivity). Absent in a browser. */
    HeemTapped?: {
      /** The id of the notification that was touched in the shade, once. */
      take(): string;
    };
  }
}

/** The shell says so when a notification is touched while the page is there. */
const TAPPED_EVENT = "heem-notification-tapped";

/**
 * Calls `onTap` with the id of a notification that was touched in the phone's
 * own list: at once for the touch that started the app, and for each later one.
 */
export function watchTappedNotification(
  onTap: (notificationId: string) => void,
): () => void {
  const take = () => {
    const id = window.HeemTapped?.take();
    if (id) onTap(id);
  };
  take();
  window.addEventListener(TAPPED_EVENT, take);
  return () => window.removeEventListener(TAPPED_EVENT, take);
}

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
