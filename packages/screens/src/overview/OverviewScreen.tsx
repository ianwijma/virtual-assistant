import { House } from "@heem/assets/icons";
import type { Notification } from "@heem/bridge";
import {
  Character,
  Icon,
  NotificationDay,
  NotificationItem,
  NotificationList,
  NotificationListHead,
  NotificationListQuiet,
  NotificationSection,
  RowTime,
  SnoozedLine,
  TopBar,
} from "@heem/ui";
import type { ReactNode } from "react";
import { NarrowPage } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { kindIcons, kindWords } from "./kinds";
import { isSnoozed, needYouCount, sortIntoSections } from "./sections";

export type OverviewScreenProps = {
  notifications: Notification[];
  /** The assistant's name, for the card on top: "Talk to Juno". */
  assistantName: string;
  onTalk: () => void;
  widthClass: WidthClass;
  /** The signed-in person: a notification they have not seen is new. */
  personId: string;
  /** The time now, in milliseconds. */
  now: number;
};

function clock(timestamp: number): string {
  return new Date(timestamp).toLocaleTimeString("en-GB", {
    hour: "2-digit",
    minute: "2-digit",
  });
}

/**
 * The Overview: the assistant's card, then Notifications in three sections.
 * Narrow it is glass cards over the backdrop; from 600 plain cards under a
 * page head, in a list at most 640 wide.
 */
export function OverviewScreen({
  notifications,
  assistantName,
  onTalk,
  widthClass,
  personId,
  now,
}: OverviewScreenProps) {
  const plain = widthClass !== "narrow";
  const sections = sortIntoSections(notifications, now, personId);
  const quiet =
    notifications.length === 0 ||
    (sections.needsAttention.length === 0 &&
      sections.beingWorkedOn.length === 0 &&
      sections.settled.length === 0);

  const row = (notification: Notification, dimmed: boolean): ReactNode => {
    const snoozed = isSnoozed(notification, now);
    return (
      <NotificationItem
        key={notification.notification_id}
        plain={plain}
        dimmed={dimmed || snoozed}
        fresh={!notification.seen_by.includes(personId)}
        onClick={() => {}}
        leading={<Icon icon={kindIcons[notification.kind]} />}
        title={notification.title}
        description={
          snoozed && notification.snoozed_until !== undefined ? (
            <SnoozedLine
              kind={kindWords[notification.kind]}
              until={clock(notification.snoozed_until)}
            />
          ) : (
            notification.body
          )
        }
        end={<RowTime>{clock(notification.arrived_at)}</RowTime>}
      />
    );
  };

  const list = (
    <>
      {plain ? (
        <NotificationListHead
          icon={<Icon icon={House} />}
          title="Overview"
          count={needYouCount(notifications, now)}
          sentence="Questions, reminders and what is running."
        />
      ) : null}
      <NotificationList wide={plain}>
        <NotificationItem
          plain={plain}
          onClick={onTalk}
          leading={<Character size={16} />}
          title={`Talk to ${assistantName}`}
          description={`Tap or say “Hey ${assistantName}”`}
        />
        {quiet ? (
          <NotificationListQuiet />
        ) : (
          <>
            <NotificationSection title="Needs attention" attention>
              {sections.needsAttention.map((entry) => row(entry, false))}
            </NotificationSection>
            <NotificationSection title="Being worked on">
              {sections.beingWorkedOn.map((entry) => row(entry, false))}
            </NotificationSection>
            <NotificationSection title="Settled" byDay>
              {sections.settled.map((day) => (
                <NotificationDay key={day.dayLabel} label={day.dayLabel}>
                  {day.notifications.map((entry) => row(entry, true))}
                </NotificationDay>
              ))}
            </NotificationSection>
          </>
        )}
      </NotificationList>
    </>
  );
  if (plain) return <div className="p-4">{list}</div>;
  return <NarrowPage bar={<TopBar title="Overview" />}>{list}</NarrowPage>;
}
