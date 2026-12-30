// The notification of the browser that the person touched: the service worker
// says it in a message, or, when no page was open, in the address it opens.
import {
  isShownRing,
  TAPPED_PARAMETER,
  tappedIdOf,
} from "../serviceWorker/shownNotification";

/** A touch that no page of the app took up by then is not followed any more. */
const KEPT_MS = 60_000;

export function createTappedNotifications(
  serviceWorker: ServiceWorkerContainer | undefined = navigator.serviceWorker,
) {
  let waiting: { notificationId: string; at: number } | undefined;
  let watcher: ((notificationId: string) => void) | undefined;
  const tapped = (notificationId: string) => {
    // It has no row to open: what rings is over every page already.
    if (isShownRing(notificationId)) return;
    if (watcher) watcher(notificationId);
    else waiting = { notificationId, at: Date.now() };
  };

  const address = new URL(window.location.href);
  const atStart = address.searchParams.get(TAPPED_PARAMETER);
  if (atStart !== null) {
    address.searchParams.delete(TAPPED_PARAMETER);
    history.replaceState(history.state, "", address);
    tapped(atStart);
  }
  serviceWorker?.addEventListener("message", ({ data }) => {
    const notificationId = tappedIdOf(data);
    if (notificationId !== undefined) tapped(notificationId);
  });
  // Without it the browser holds the messages back.
  serviceWorker?.startMessages();

  return {
    watch(onTap: (notificationId: string) => void) {
      watcher = onTap;
      const kept = waiting;
      waiting = undefined;
      if (kept && Date.now() - kept.at <= KEPT_MS) onTap(kept.notificationId);
      return () => {
        if (watcher === onTap) watcher = undefined;
      };
    },
    /** For another person: the touch was on a notification of the last one. */
    forget() {
      waiting = undefined;
    },
  };
}
