import type { Notification, Section } from "@heem/bridge";
import {
  NotificationItem,
  NotificationList,
  NotificationSection,
  RowTime,
} from "@heem/ui";
import { kindIcon, timeLabel } from "./present";

const sections: { section: Section; title: string; attention?: boolean }[] = [
  { section: "needs_attention", title: "Needs attention", attention: true },
  { section: "being_worked_on", title: "Being worked on" },
  { section: "settled", title: "Settled" },
];

export type NotificationsViewProps = {
  /** Every notification, the newest first. */
  notifications: readonly Notification[];
};

/**
 * The Notifications view: three sections, from each notification's own
 * `section`. Actions and keyboard shortcuts are not wired yet.
 */
export function NotificationsView({ notifications }: NotificationsViewProps) {
  const now = Date.now();
  return (
    <NotificationList wide>
      {sections.map(({ section, title, attention }) => (
        <NotificationSection key={section} title={title} attention={attention}>
          {notifications
            .filter((notification) => notification.section === section)
            .map((notification) => (
              <NotificationItem
                key={notification.notification_id}
                plain
                dimmed={section === "settled"}
                leading={kindIcon(notification.kind)}
                title={notification.title}
                description={notification.body}
                end={
                  <RowTime>{timeLabel(notification.arrived_at, now)}</RowTime>
                }
              />
            ))}
        </NotificationSection>
      ))}
    </NotificationList>
  );
}
