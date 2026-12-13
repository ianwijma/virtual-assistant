import type { Bridge, DeviceNotifications, Notification } from "@heem/bridge";
import {
  applyNotificationMessage,
  type NotificationMessageType,
} from "@heem/screens";
import { useEffect, useState } from "react";

const liveTypes: NotificationMessageType[] = [
  "notifications.delivered",
  "notifications.changed",
  "notifications.removed",
];

/**
 * The notifications delivered to this device: read from the device's copy at
 * mount and after each welcome (so they are there after a restart), then kept
 * by the live delivered, changed and removed messages.
 */
export function useDeliveredNotifications(bridge: Bridge): Notification[] {
  const [notifications, setNotifications] = useState<Notification[]>([]);

  useEffect(() => {
    let stopped = false;
    // Live messages that came while a read was out: applied on top of its answer.
    let reading = 0;
    let missed: Array<[NotificationMessageType, unknown]> = [];

    const read = () => {
      reading += 1;
      bridge
        .request("device_copy.notifications_read", {})
        .then((answer) => {
          // A failed read (`device_copy.read_failed`) has no list: keep the last one.
          if (answer.type !== "device_copy.notifications") {
            console.warn("launcher: could not read notifications", answer.body);
            return;
          }
          if (stopped) return;
          const held = (answer.body as DeviceNotifications).notifications ?? [];
          setNotifications(
            missed.reduce(
              (list, [type, body]) =>
                applyNotificationMessage(list, type, body as never),
              held,
            ),
          );
        })
        .catch((error) =>
          console.warn("launcher: could not read notifications", error),
        )
        .finally(() => {
          reading -= 1;
          if (reading === 0) missed = [];
        });
    };

    read();
    const stops = [
      bridge.on("session.welcome", read),
      // A new grant: the device's copy was emptied by a sign-out or a pairing
      // with another server, so drop the list and read what the copy holds now.
      bridge.on("signin.granted", () => {
        missed = [];
        setNotifications([]);
        read();
      }),
      ...liveTypes.map((type) =>
        bridge.on(type, (body) => {
          if (reading > 0) missed.push([type, body]);
          setNotifications((list) =>
            applyNotificationMessage(list, type, body as never),
          );
        }),
      ),
    ];
    return () => {
      stopped = true;
      for (const stop of stops) stop();
    };
  }, [bridge]);

  return notifications;
}
