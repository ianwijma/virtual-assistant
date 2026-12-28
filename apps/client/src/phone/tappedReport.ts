import type { Bridge, Notification } from "@heem/bridge";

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
 * Calls `onReport` when the person touched the notification of a feedback
 * report, with the report's key. The server names the report only to an admin.
 * `bridge` is the notification hub's, which hands out what came before too: a
 * touch can start the app, and then the page comes after the notification.
 */
export function watchTappedReport(
  bridge: Bridge,
  onReport: (reportKey: string) => void,
): () => void {
  let tappedId = "";
  const known = new Map<string, Notification>();
  const look = () => {
    const notification = known.get(tappedId);
    if (!notification) return;
    tappedId = "";
    if (notification.feedback_report_key) {
      onReport(notification.feedback_report_key);
    }
  };
  const learn = ({ notification }: { notification: Notification }) => {
    known.set(notification.notification_id, notification);
    look();
  };
  const take = () => {
    tappedId = window.HeemTapped?.take() || tappedId;
    look();
  };
  take();
  const stops = [
    bridge.on("notifications.delivered", learn),
    bridge.on("notifications.changed", learn),
    bridge.on("notifications.removed", ({ notification_id }) => {
      known.delete(notification_id);
    }),
  ];
  window.addEventListener(TAPPED_EVENT, take);
  return () => {
    window.removeEventListener(TAPPED_EVENT, take);
    for (const stop of stops) stop();
  };
}
