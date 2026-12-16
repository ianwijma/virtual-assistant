import type {
  NotificationChanged,
  NotificationDelivered,
  NotificationRemoved,
} from "@heem/bridge";
import type { NotificationFeed } from "./notifications/feed";

/**
 * The fake feed of a development build in a browser, with the samples
 * delivered once after start. The fake and the samples load behind
 * `import.meta.env.DEV` at the call site, so a release build holds none.
 */
export function devNotificationFeed(): NotificationFeed {
  const delivered = new Set<(body: NotificationDelivered) => void>();
  const changed = new Set<(body: NotificationChanged) => void>();
  const removed = new Set<(body: NotificationRemoved) => void>();
  const walk = new URLSearchParams(location.search).has("walk");
  void import("./notifications/feed.fake").then((fake) => {
    const feed = fake.fakeNotificationFeed();
    feed.onDelivered((body) => {
      for (const handler of [...delivered]) handler(body);
    });
    feed.onChanged((body) => {
      for (const handler of [...changed]) handler(body);
    });
    feed.onRemoved((body) => {
      for (const handler of [...removed]) handler(body);
    });
    if (walk) return;
    setTimeout(() => feed.deliver(fake.sampleReminder), 1000);
    setTimeout(() => feed.deliver(fake.sampleTimer), 1300);
    setTimeout(() => feed.deliver(fake.sampleQuestion), 1600);
  });
  const register = <T>(handlers: Set<(body: T) => void>) => {
    return (handler: (body: T) => void) => {
      handlers.add(handler);
      return () => {
        handlers.delete(handler);
      };
    };
  };
  return {
    onDelivered: register(delivered),
    onChanged: register(changed),
    onRemoved: register(removed),
    // The fake keeps no receipts.
    onConfirmed: () => () => {},
    onConnected: () => () => {},
    sendReceived: () => {},
  };
}
