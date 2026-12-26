import { Bug, EnvelopeSimple, Lightbulb } from "@heem/assets/icons";
import type { Notification, Section } from "@heem/bridge";
import {
  Icon,
  NotificationItem,
  type NotificationSectionName,
  RowTime,
  SnoozedLine,
} from "@heem/ui";
import type { ReactNode } from "react";
import { ApprovalOutcome, approvalOutcome } from "./ApprovalOutcome";
import { kindIcons, kindWords } from "./kinds";
import { isSnoozed } from "./sections";

/** The source name of a new email's notification. */
const emailSource = "email";
/** The source name of a report's notification. */
const feedbackSource = "Feedback";

/** Nobody knows whether a reply to its email went out: every device says so. */
export function maybeReplied(notification: Notification): boolean {
  return (
    notification.reply_may_have_gone_out === true &&
    notification.answer_text === undefined
  );
}
export const maybeRepliedWords = "A reply may already have been sent";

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

export type NotificationRowActions = {
  onAcknowledge?: (notificationId: string) => void;
  onSnooze?: (notificationId: string) => void;
  onSettle?: (notificationId: string) => void;
  onMoveTo?: (notificationId: string, section: Section) => void;
  onOpen?: (notification: Notification) => void;
};

export type NotificationRowProps = NotificationRowActions & {
  notification: Notification;
  /** The signed-in person: a notification they have not seen is new. */
  personId?: string;
  /** The time now, in milliseconds. */
  now: number;
  plain?: boolean;
  dimmed?: boolean;
  /** The buttons at the end; without them the time it arrived. */
  buttons?: ReactNode;
};

/** A notification's own row, with the menu of its actions. */
export function NotificationRow({
  notification,
  personId,
  now,
  plain,
  dimmed,
  buttons,
  onAcknowledge,
  onSnooze,
  onSettle,
  onMoveTo,
  onOpen,
}: NotificationRowProps) {
  const snoozed = isSnoozed(notification, now);
  return (
    <NotificationItem
      plain={plain}
      dimmed={dimmed || snoozed}
      fresh={personId !== undefined && !notification.seen_by.includes(personId)}
      onClick={() => onOpen?.(notification)}
      section={sectionNames[notification.section]}
      onAcknowledge={
        onAcknowledge &&
        !notification.needs_answer &&
        (personId === undefined ||
          notification.owner.type === "household" ||
          notification.owner.person === personId)
          ? () => onAcknowledge(notification.notification_id)
          : undefined
      }
      onSnooze={onSnooze && (() => onSnooze(notification.notification_id))}
      onSettle={onSettle && (() => onSettle(notification.notification_id))}
      onMoveTo={
        onMoveTo &&
        ((name) => onMoveTo(notification.notification_id, sectionsByName[name]))
      }
      leading={<Icon icon={rowIcon(notification)} />}
      title={notification.title}
      description={
        snoozed && notification.snoozed_until !== undefined ? (
          <SnoozedLine
            kind={kindWords[notification.kind]}
            until={clock(notification.snoozed_until)}
          />
        ) : maybeReplied(notification) ? (
          maybeRepliedWords
        ) : (
          notification.body
        )
      }
      end={
        buttons ??
        (approvalOutcome(notification) ? (
          <ApprovalOutcome outcome={approvalOutcome(notification)} />
        ) : (
          <RowTime>{clock(notification.arrived_at)}</RowTime>
        ))
      }
    />
  );
}
