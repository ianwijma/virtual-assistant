import type { Notification } from "@heem/bridge";
import { NotificationStack } from "@heem/ui";
import { kindIcon, timeLabel } from "./present";

export type NotificationCardsProps = {
  /** The cards, the newest first. */
  cards: readonly Notification[];
  /**
   * The list is open. Given, the app decides: the stack asks with
   * `onListOpenChange` and shows what this says.
   */
  listOpen?: boolean;
  /** Called when the stack asks to open or close. */
  onListOpenChange?: (open: boolean) => void;
  /**
   * A question waits for an answer. The cards stay in view, but touches go
   * through them: in a short window they can lie over its buttons.
   */
  held?: boolean;
};

/**
 * The layer at the top right with the stack of cards. It never takes
 * focus, and lets every touch through except on the cards themselves.
 * A card has no buttons (decision 601): one that needs an answer is
 * answered or dismissed in Notifications, which calls the hook's
 * `dismiss` to take the card away.
 */
export function NotificationCards({
  cards,
  listOpen,
  onListOpenChange,
  held,
}: NotificationCardsProps) {
  const now = Date.now();
  return (
    <div
      data-notification-cards=""
      className="pointer-events-none fixed top-4 right-4 bottom-4 z-[200] flex flex-col items-end"
    >
      <NotificationStack
        className={held ? undefined : "pointer-events-auto"}
        open={listOpen}
        onOpenChange={onListOpenChange}
        notifications={cards.map((card) => ({
          id: card.notification_id,
          icon: kindIcon(card.kind),
          title: card.source_name,
          time: timeLabel(card.arrived_at, now),
          text: card.title,
          state: card.needs_answer ? ("asking" as const) : undefined,
        }))}
      />
    </div>
  );
}
