import type { Bridge, Notification, NotificationAction } from "@heem/bridge";
import {
  ApprovalButtons,
  ApprovalView,
  CardGoneLine,
  EmptyLine,
  type NotificationCardHostProps,
  WaitLine,
} from "@heem/ui";
import { useSharedListsCopy } from "../lists/useListsCopy";
import { NotificationRow } from "../overview/NotificationRow";
import { useNotifications } from "../overview/useNotifications";
import { useApprovalAnswer } from "./approvalAnswers";
import { useStillThere } from "./useStillThere";

/** What the server writes on the item of an approval nobody answered in time. */
const EXPIRED = "Expired";

/**
 * What an app gives the card host as `notificationCard`. The bridge hands the
 * card the notifications that arrived before it was drawn. `useConnected` says
 * whether home can be reached: without it no answer is sent.
 */
export function notificationCards(bridge: Bridge, useConnected: () => boolean) {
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
      <Approval
        bridge={bridge}
        notification={notification}
        useConnected={useConnected}
      />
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
  bridge,
  notification,
  useConnected,
}: {
  bridge: Bridge;
  notification: Notification;
  useConnected: () => boolean;
}) {
  const connected = useConnected();
  const { sent, waiting, note, answer } = useApprovalAnswer(
    bridge,
    notification.notification_id,
    connected,
  );
  const outcome = notification.answer_text;
  if (outcome === EXPIRED) {
    return <EmptyLine className="p-[0]!">This request has expired.</EmptyLine>;
  }
  const view = notification.approval_view;
  if (view) {
    return (
      <ApprovalView
        assistantName={view.assistant_name}
        description={view.tool_description}
        rows={view.rows}
        toolName={view.tool_name}
        sent={sent}
        waiting={waiting}
        note={note}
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
          sent={sent}
          waiting={waiting}
          note={note}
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
