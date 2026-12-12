import type { Notification, NotificationId } from "@heem/bridge";

/** How long a card stays at the top right, in milliseconds. */
export const CARD_STAY_MS = 8000;

/** A card that needs an answer stays until it is answered. */
export function needsAnswer(notification: Notification): boolean {
  return notification.needs_answer;
}

export type CardShelf = {
  /** Shows a card on top. A card with the same id is replaced. */
  add(notification: Notification): void;
  /** Replaces a card still shown, where it is. No card is added. A settled one is dismissed. */
  update(notification: Notification): void;
  /** Removes a card now. */
  dismiss(id: NotificationId): void;
  /**
   * While the list is open no card leaves. When it closes, every card
   * that can time out gets a fresh CARD_STAY_MS.
   */
  setListOpen(open: boolean): void;
  /** The cards shown, the newest first. A new array on every change. */
  cards(): readonly Notification[];
  subscribe(listener: () => void): () => void;
  /** Stops every timer. */
  dispose(): void;
};

/** The cards on screen and the timers that remove them. No framework. */
export function createCardShelf(): CardShelf {
  let shown: readonly Notification[] = [];
  let listOpen = false;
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
    changed();
  };
  const start = (notification: Notification) => {
    const id = notification.notification_id;
    stop(id);
    if (listOpen || needsAnswer(notification)) return;
    timers.set(
      id,
      setTimeout(() => remove(id), CARD_STAY_MS),
    );
  };

  return {
    add(notification) {
      shown = [
        notification,
        ...shown.filter(
          (c) => c.notification_id !== notification.notification_id,
        ),
      ];
      start(notification);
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
    setListOpen(open) {
      if (open === listOpen) return;
      listOpen = open;
      for (const card of shown) {
        if (open) stop(card.notification_id);
        else start(card);
      }
    },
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
