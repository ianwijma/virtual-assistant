import type { Notification, NotificationId } from "@heem/bridge";

/** How long a card stays at the top right, in milliseconds. */
export const CARD_STAY_MS = 8000;

/** What a card says of a clipboard item another device sent here. It is no
 * notification of the server: only this device knows it, and only as a card. */
export type SentItemCard = {
  notification_id: NotificationId;
  /** The name of the device that sent the item. */
  sending_device_name: string;
  arrived_at: number;
  needs_answer: false;
  section: "needs_attention";
};

/** Says that the microphone is muted, to a person who wants to talk. Only this
 * device knows it, as with a sent clipboard item. */
export type MutedCard = {
  notification_id: NotificationId;
  microphone_muted: true;
  arrived_at: number;
  needs_answer: false;
  section: "needs_attention";
};

/** What the shelf holds. */
export type ShelfCard = Notification | SentItemCard | MutedCard;

/** A card that needs an answer stays until it is answered. */
export function needsAnswer(card: ShelfCard): boolean {
  return card.needs_answer;
}

export type CardShelf = {
  /** Shows a card on top. A card with the same id is replaced. */
  add(card: ShelfCard): void;
  /** Replaces a card still shown, where it is. No card is added. A settled one is dismissed. */
  update(notification: Notification): void;
  /** Removes a card now. */
  dismiss(id: NotificationId): void;
  /** Removes every card now. */
  clear(): void;
  /**
   * While the list is open no card leaves. When it closes, every card
   * that can time out gets a fresh CARD_STAY_MS. With no cards the list
   * does not open, and it closes when the last card is removed.
   */
  setListOpen(open: boolean): void;
  /** Whether the list is open. */
  listOpen(): boolean;
  /**
   * While held no card leaves. On release every card that can time out
   * gets a fresh CARD_STAY_MS, unless the list is open.
   */
  holdCards(held: boolean): void;
  /** Whether the cards are held. */
  cardsHeld(): boolean;
  /** The cards shown, the newest first. A new array on every change. */
  cards(): readonly ShelfCard[];
  subscribe(listener: () => void): () => void;
  /** Stops every timer. */
  dispose(): void;
};

/** The cards on screen and the timers that remove them. No framework. */
export function createCardShelf(): CardShelf {
  let shown: readonly ShelfCard[] = [];
  let isListOpen = false;
  let isHeld = false;
  const timers = new Map<NotificationId, ReturnType<typeof setTimeout>>();
  const listeners = new Set<() => void>();

  const changed = () => {
    for (const listener of [...listeners]) listener();
  };
  const stop = (id: NotificationId) => {
    const timer = timers.get(id);
    if (timer !== undefined) clearTimeout(timer);
    timers.delete(id);
  };
  const remove = (id: NotificationId) => {
    stop(id);
    shown = shown.filter((card) => card.notification_id !== id);
    if (shown.length === 0) isListOpen = false;
    changed();
  };
  const start = (card: ShelfCard) => {
    const id = card.notification_id;
    stop(id);
    if (isListOpen || isHeld || needsAnswer(card)) return;
    timers.set(
      id,
      setTimeout(() => remove(id), CARD_STAY_MS),
    );
  };
  // Stops every card's timer and starts those that may run now.
  const restart = () => {
    for (const card of shown) start(card);
  };

  return {
    add(card) {
      shown = [
        card,
        ...shown.filter((c) => c.notification_id !== card.notification_id),
      ];
      start(card);
      changed();
    },
    update(notification) {
      const id = notification.notification_id;
      if (!shown.some((card) => card.notification_id === id)) return;
      // A settled notification is answered or done: its card goes.
      if (notification.section === "settled") {
        remove(id);
        return;
      }
      const before = shown.find((card) => card.notification_id === id);
      shown = shown.map((card) =>
        card.notification_id === id ? notification : card,
      );
      // The timer restarts only when the card's need for an answer changes.
      if (before && needsAnswer(before) !== needsAnswer(notification))
        start(notification);
      changed();
    },
    dismiss(id) {
      if (shown.some((card) => card.notification_id === id)) remove(id);
    },
    clear() {
      if (shown.length === 0) return;
      for (const card of shown) stop(card.notification_id);
      shown = [];
      isListOpen = false;
      changed();
    },
    setListOpen(open) {
      if (open === isListOpen || (open && shown.length === 0)) return;
      isListOpen = open;
      restart();
      changed();
    },
    listOpen: () => isListOpen,
    holdCards(held) {
      if (held === isHeld) return;
      isHeld = held;
      restart();
      changed();
    },
    cardsHeld: () => isHeld,
    cards: () => shown,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    dispose() {
      for (const id of [...timers.keys()]) stop(id);
    },
  };
}
