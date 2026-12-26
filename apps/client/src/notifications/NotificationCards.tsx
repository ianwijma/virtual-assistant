import { ClipboardText, MicrophoneSlash } from "@heem/assets/icons";
import { Icon, NotificationStack, type NotificationStackProps } from "@heem/ui";
import type { ShelfCard } from "./cardShelf";
import { kindIcon, timeLabel } from "./present";

/** One card of the stack, as the stack draws it. */
export type CardEntry = NotificationStackProps["notifications"][number];

/** A card of the shelf, as the stack draws it. */
export function cardEntry(card: ShelfCard, now: number): CardEntry {
  const common = {
    id: card.notification_id,
    time: timeLabel(card.arrived_at, now),
  };
  if ("sending_device_name" in card)
    return {
      ...common,
      icon: <Icon icon={ClipboardText} />,
      title: "Clipboard",
      text: `${card.sending_device_name} sent you an item.`,
    };
  if ("microphone_muted" in card)
    return {
      ...common,
      icon: <Icon icon={MicrophoneSlash} className="text-danger" />,
      title: "Microphone muted",
      text: "Unmute it to talk.",
    };
  return {
    ...common,
    icon: kindIcon(card.kind),
    title: card.source_name,
    text: card.title,
    state: card.needs_answer ? "asking" : undefined,
  };
}

export type NotificationCardsProps = {
  /** The cards, the newest first. */
  cards: readonly ShelfCard[];
  /** The timers that ring now, above the cards. */
  ringing?: readonly CardEntry[];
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
  ringing = [],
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
        notifications={[
          ...ringing,
          ...cards.map((card) => cardEntry(card, now)),
        ]}
      />
    </div>
  );
}
