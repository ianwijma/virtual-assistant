import { House } from "@heem/assets/icons";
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
  TopBar,
  WaitingCount,
} from "@heem/ui";
import type { ReactNode } from "react";
import { NarrowPage } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { useQuiet } from "../quiet/QuietProvider";
import { NotificationRow } from "./NotificationRow";
import { needYouCount, sortIntoSections } from "./sections";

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
  /** Show the Settled section. Default true; the household tablet leaves it out. */
  settledShown?: boolean;
};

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
  settledShown = true,
}: OverviewScreenProps) {
  const plain = widthClass !== "narrow";
  const { away, waitingCount } = useQuiet();
  const sections = sortIntoSections(notifications, now, personId);
  const quiet =
    notifications.length === 0 ||
    (sections.needsAttention.length === 0 &&
      sections.beingWorkedOn.length === 0 &&
      (!settledShown || sections.settled.length === 0));

  const row = (notification: Notification, dimmed: boolean): ReactNode => (
    <NotificationRow
      key={notification.notification_id}
      notification={notification}
      personId={personId}
      now={now}
      plain={plain}
      dimmed={dimmed}
      buttons={rowButtons?.(notification)}
      onAcknowledge={onAcknowledge}
      onSnooze={onSnooze}
      onSettle={onSettle}
      onMoveTo={onMoveTo}
      onOpen={onOpen}
    />
  );

  const list = (
    <>
      {notice}
      {plain ? (
        <NotificationListHead
          icon={<Icon icon={House} />}
          title={
            <span className="flex flex-wrap items-center gap-3">
              Overview
              {waitingCount ? (
                <WaitingCount count={waitingCount} form="wide" />
              ) : null}
            </span>
          }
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
          description={
            away
              ? "Home cannot be reached."
              : `Tap or say “Hey ${assistantName}”`
          }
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
            {settledShown ? (
              <NotificationSection title="Settled" byDay>
                {sections.settled.map((day) => (
                  <NotificationDay key={day.dayLabel} label={day.dayLabel}>
                    {day.notifications.map((entry) => row(entry, true))}
                  </NotificationDay>
                ))}
              </NotificationSection>
            ) : null}
          </>
        )}
      </NotificationList>
    </>
  );
  if (plain) return <div className="p-4">{list}</div>;
  return (
    <NarrowPage bar={<TopBar title="Overview" waitingCount={waitingCount} />}>
      {list}
    </NarrowPage>
  );
}
