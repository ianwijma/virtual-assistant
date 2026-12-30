// A notification as the browser shows it. The page and the service worker share
// this: what one of them shows, the other reads.

/** The script of the service worker, next to the page. */
export const SERVICE_WORKER_FILE = "service-worker.js";

/** In the address of a page that a touch opened. */
export const TAPPED_PARAMETER = "notification";

const TAPPED_MESSAGE = "heem.notification-tapped";

export type ShownWords = { title: string; body: string };

export type ShownData = { notificationId: string };

export const tagOf = (notificationId: string) =>
  `heem.notification.${notificationId}`;

const RING_PREFIX = "ring.";

/** The id of a ring that the page shows itself. Home has no notification of it. */
export const shownIdOfRing = (id: string) => `${RING_PREFIX}${id}`;

export const isShownRing = (notificationId: string) =>
  notificationId.startsWith(RING_PREFIX);

/** What `showNotification` takes beside the title. */
export type ShownOptions = NotificationOptions & {
  data: ShownData;
  /** TypeScript lacks it: a notification with the same tag alerts again. */
  renotify: boolean;
};

export function shownOptions(
  notificationId: string,
  {
    body,
    icon,
    isSilent,
    alertsAgain,
  }: {
    body: string;
    icon: string;
    isSilent: boolean;
    alertsAgain: boolean;
  },
): ShownOptions {
  return {
    body,
    icon,
    tag: tagOf(notificationId),
    data: { notificationId },
    silent: isSilent,
    renotify: alertsAgain,
  };
}

/** The id in the `data` of a shown notification, or in a message about one. */
export const notificationIdOf = (value: unknown) => {
  const id = (value as Partial<ShownData> | null | undefined)?.notificationId;
  return typeof id === "string" ? id : undefined;
};

/** What the worker posts to the page that was touched. */
export const tappedMessage = (notificationId: string) => ({
  type: TAPPED_MESSAGE,
  notificationId,
});

export const tappedIdOf = (message: unknown) =>
  (message as { type?: unknown } | null | undefined)?.type === TAPPED_MESSAGE
    ? notificationIdOf(message)
    : undefined;
