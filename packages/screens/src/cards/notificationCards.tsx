import type { Bridge, Notification, NotificationAction } from "@heem/bridge";
import {
  ApprovalButtons,
  ApprovalView,
  CardGoneLine,
  EmptyLine,
  type NotificationCardHostProps,
  WaitLine,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { useSharedListsCopy } from "../lists/useListsCopy";
import { NotificationRow } from "../overview/NotificationRow";
import { useNotifications } from "../overview/useNotifications";
import { useStillThere } from "./useStillThere";

/** How long the buttons wait for the server before they take a press again. */
const ANSWER_WAIT_MS = 10_000;

/** What the server writes on the item of an approval nobody answered in time. */
const EXPIRED = "Expired";

/**
 * What an app gives the card host as `notificationCard`. The bridge hands the
 * card the notifications that arrived before it was drawn.
 */
export function notificationCards(bridge: Bridge) {
  return function NotificationCardPart({
    cardName,
    notificationId,
  }: NotificationCardHostProps) {
    const notification = useNotifications(bridge).find(
      (entry) => entry.notification_id === notificationId,
    );
    const presence = useStillThere(notification !== undefined);
    if (!notification) {
      return presence === "gone" ? <CardGoneLine /> : <WaitLine />;
    }
    const act = (action: NotificationAction) => {
      bridge.send("notifications.acted", {
        notification_id: notificationId,
        action,
      });
    };
    return cardName === "ApprovalPrompt" ? (
      <Approval notification={notification} act={act} />
    ) : (
      <NotificationRow
        plain
        notification={notification}
        now={Date.now()}
        onAcknowledge={() => act({ type: "acknowledge" })}
        onSnooze={() => act({ type: "snooze" })}
        onSettle={() => act({ type: "move", section: "settled" })}
        onMoveTo={(_, section) => act({ type: "move", section })}
      />
    );
  };
}

/** What an app gives the card host as `usePersonPhotos`. */
export function personPhotos(bridge: Bridge) {
  return function usePersonPhotos() {
    return useSharedListsCopy(bridge).photos;
  };
}

/**
 * An approval, as its notification has it. It shows an answer only once the
 * notification holds one, wherever it was given.
 */
function Approval({
  notification,
  act,
}: {
  notification: Notification;
  act: (action: NotificationAction) => void;
}) {
  const [sending, setSending] = useState(false);
  useEffect(() => {
    if (!sending) return;
    const timer = setTimeout(() => setSending(false), ANSWER_WAIT_MS);
    return () => clearTimeout(timer);
  }, [sending]);
  const outcome = notification.answer_text;
  if (outcome === EXPIRED) {
    return <EmptyLine className="p-[0]!">This request has expired.</EmptyLine>;
  }
  const answer = (type: "approve" | "refuse") => {
    if (sending) return;
    setSending(true);
    act({ type });
  };
  const view = notification.approval_view;
  if (view) {
    return (
      <ApprovalView
        assistantName={view.assistant_name}
        description={view.tool_description}
        rows={view.rows}
        toolName={view.tool_name}
        sending={sending}
        outcome={outcome}
        onApprove={() => answer("approve")}
        onDeny={() => answer("refuse")}
      />
    );
  }
  // A tool that reads its call back itself: the title says what is asked.
  return (
    <div className="flex min-w-[0] flex-col gap-3">
      <p className="type-heading m-0 whitespace-pre-wrap text-text [overflow-wrap:anywhere]">
        {notification.title}
      </p>
      {outcome === undefined ? (
        <ApprovalButtons
          sending={sending}
          onApprove={() => answer("approve")}
          onDeny={() => answer("refuse")}
        />
      ) : (
        <p role="status" className="type-body-strong m-0 text-text-2">
          {outcome}
        </p>
      )}
    </div>
  );
}
