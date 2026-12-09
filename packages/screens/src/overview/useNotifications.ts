import type { Bridge, Notification } from "@heem/bridge";
import { useEffect, useState } from "react";
import { applyNotificationMessage } from "./sections";

/** The notifications of the bridge: delivered, changed and removed keep the list. */
export function useNotifications(bridge: Bridge): Notification[] {
  const [notifications, setNotifications] = useState<Notification[]>([]);
  useEffect(() => {
    const stops = [
      bridge.on("notifications.delivered", (body) =>
        setNotifications((list) =>
          applyNotificationMessage(list, "notifications.delivered", body),
        ),
      ),
      bridge.on("notifications.changed", (body) =>
        setNotifications((list) =>
          applyNotificationMessage(list, "notifications.changed", body),
        ),
      ),
      bridge.on("notifications.removed", (body) =>
        setNotifications((list) =>
          applyNotificationMessage(list, "notifications.removed", body),
        ),
      ),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);
  return notifications;
}
