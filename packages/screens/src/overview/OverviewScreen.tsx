import { Bug, EnvelopeSimple, House, Lightbulb } from "@heem/assets/icons";
import type { Notification, Section } from "@heem/bridge";
import {
  Character,
  Icon,
  NotificationDay,
  NotificationItem,
  NotificationList,
  NotificationListHead,
  NotificationListQuiet,
  NotificationSection,
  type NotificationSectionName,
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
  /** The row menu: acknowledge (only a notification that needs no answer), snooze (until tomorrow morning), settle, move to a section. */
  onAcknowledge?: (notificationId: string) => void;
  onSnooze?: (notificationId: string) => void;
  onSettle?: (notificationId: string) => void;
  onMoveTo?: (notificationId: string, section: Section) => void;
  /**
   * The buttons at the end of a row, such as Copy code on a new email. They
   * take the place of the time. Undefined keeps the time.
   */
  rowButtons?: (notification: Notification) => ReactNode;
  /** A short notice above the list, such as a banner after a failed action. */
  notice?: ReactNode;
  /** A notification was opened. */
  onOpen?: (notification: Notification) => void;
};

/** The source name of a new email's notification. */
const emailSource = "email";
/** The source name of a report's notification. */
const feedbackSource = "Feedback";

/**
 * The icon at the start of a row. The server's heading of a report's
 * notification says which kind of report it is.
 */
function rowIcon(notification: Notification) {
  if (notification.source_name === emailSource) return EnvelopeSimple;
  if (notification.source_name === feedbackSource) {
    return notification.title.startsWith("Suggestion ") ? Lightbulb : Bug;
  }
  return kindIcons[notification.kind];
}

const sectionNames: Record<Section, NotificationSectionName> = {
  needs_attention: "attention",
  being_worked_on: "working",
  settled: "settled",
};
const sectionsByName: Record<NotificationSectionName, Section> = {
  attention: "needs_attention",
  working: "being_worked_on",
  settled: "settled",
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
  onAcknowledge,
  onSnooze,
  onSettle,
  onMoveTo,
  rowButtons,
  notice,
  onOpen,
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
    const buttons = rowButtons?.(notification);
    return (
      <NotificationItem
        key={notification.notification_id}
        plain={plain}
        dimmed={dimmed || snoozed}
        fresh={!notification.seen_by.includes(personId)}
        onClick={() => onOpen?.(notification)}
        section={sectionNames[notification.section]}
        onAcknowledge={
          onAcknowledge &&
          !notification.needs_answer &&
          (notification.owner.type === "household" ||
            notification.owner.person === personId)
            ? () => onAcknowledge(notification.notification_id)
            : undefined
        }
        onSnooze={onSnooze && (() => onSnooze(notification.notification_id))}
        onSettle={onSettle && (() => onSettle(notification.notification_id))}
        onMoveTo={
          onMoveTo &&
          ((name) =>
            onMoveTo(notification.notification_id, sectionsByName[name]))
        }
        leading={<Icon icon={rowIcon(notification)} />}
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
        end={buttons ?? <RowTime>{clock(notification.arrived_at)}</RowTime>}
      />
    );
  };

  const list = (
    <>
      {notice}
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
