import type {
  Notification,
  NotificationDelivered,
  NotificationId,
} from "@heem/bridge";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { createCardShelf, type ShelfCard } from "./cardShelf";
import type { NotificationFeed } from "./feed";
import { createNotificationHistory } from "./history";
import { createShownDeliveries } from "./shownDeliveries";

export type NotificationCards = {
  /** The cards at the top right, the newest first. */
  cards: readonly ShelfCard[];
  /** Show a card of this device itself, such as a sent clipboard item. */
  showCard(card: ShelfCard): void;
  /** Everything delivered since start, the newest first. */
  history: readonly Notification[];
  /** Whether the card list is open. */
  listOpen: boolean;
  /** Open or close the list: no card leaves while it is open. */
  setListOpen(open: boolean): void;
  /** Keep every card while a question before opening the list waits. */
  holdCards(held: boolean): void;
  /** Whether that question waits. */
  cardsHeld: boolean;
  /** Remove a card now, such as one that needs an answer. */
  dismiss(id: NotificationId): void;
  /** Remove every card now. */
  clearCards(): void;
};

/** What becomes of a notification after its delivery, for who follows it. */
export type LaterNews = {
  changed: (notification: Notification) => void;
  removed: (notificationId: NotificationId) => void;
};

/** Feed -> shelf and history -> React state. */
export function useNotificationCards(
  feed: NotificationFeed,
  /** Called once for each delivery shown for the first time (never for a change or a resend). */
  onNewDelivery?: (delivered: NotificationDelivered) => void,
  /** Also told of a delivery that was shown before: it is its latest state. */
  later?: LaterNews,
): NotificationCards {
  // The latest handlers, without resubscribing the feed when they change.
  const newDelivery = useRef(onNewDelivery);
  newDelivery.current = onNewDelivery;
  const laterNews = useRef(later);
  laterNews.current = later;
  const [shelf] = useState(createCardShelf);
  const [history] = useState(createNotificationHistory);
  const [shown] = useState(() => createShownDeliveries());

  useEffect(() => {
    const stops = [
      feed.onDelivered((delivered) => {
        const { notification, delivery_id } = delivered;
        // The server sends a delivery again until the device confirms it: a
        // delivery already shown, also before a restart, is no new card,
        // only its latest state.
        if (!shown.firstTime(delivery_id)) {
          history.update(notification);
          shelf.update(notification);
          laterNews.current?.changed(notification);
          return;
        }
        history.add(notification);
        shelf.add(notification);
        newDelivery.current?.(delivered);
      }),
      feed.onChanged(({ notification }) => {
        history.update(notification);
        shelf.update(notification);
        laterNews.current?.changed(notification);
      }),
      feed.onRemoved(({ notification_id }) => {
        history.remove(notification_id);
        shelf.dismiss(notification_id);
        laterNews.current?.removed(notification_id);
      }),
      // Saved on the server: never sent again, so no longer kept.
      feed.onConfirmed(({ delivery_ids }) => shown.forget(delivery_ids)),
      // A confirmation lost with the connection never comes by itself: the
      // receipts of what is still kept go again, and the server answers them.
      // In the app the native side does this instead (see the hub's feed).
      feed.onConnected(() => {
        const unconfirmed = shown.unconfirmed();
        if (unconfirmed.length > 0) feed.sendReceived(unconfirmed);
      }),
    ];
    return () => {
      for (const stop of stops) stop();
      shelf.dispose();
    };
  }, [feed, shelf, history, shown]);

  const cards = useSyncExternalStore(shelf.subscribe, shelf.cards);
  const listOpen = useSyncExternalStore(shelf.subscribe, shelf.listOpen);
  const cardsHeld = useSyncExternalStore(shelf.subscribe, shelf.cardsHeld);
  const kept = useSyncExternalStore(history.subscribe, history.all);
  return {
    cards,
    showCard: shelf.add,
    history: kept,
    listOpen,
    setListOpen: shelf.setListOpen,
    holdCards: shelf.holdCards,
    cardsHeld,
    dismiss: shelf.dismiss,
    clearCards: shelf.clear,
  };
}
