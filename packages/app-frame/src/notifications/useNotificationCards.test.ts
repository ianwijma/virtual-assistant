import { expect, test, vi } from "vitest";
import { fakeNotificationFeed, sampleReminder } from "./feed.fake";
import { useNotificationCards } from "./useNotificationCards";

// The hook runs outside a page: React's hooks run in place, once.
vi.mock("react", () => ({
  useState: <T>(initial: T | (() => T)) => [
    typeof initial === "function" ? (initial as () => T)() : initial,
    () => {},
  ],
  useRef: <T>(current: T) => ({ current }),
  useEffect: (effect: () => void) => effect(),
  useSyncExternalStore: <T>(_subscribe: unknown, snapshot: () => T) =>
    snapshot(),
}));

test("onNewDelivery is called once for a delivery, not for a resend or a change", () => {
  const feed = fakeNotificationFeed();
  const arrivals: string[] = [];
  useNotificationCards(feed, ({ arrival }) => arrivals.push(arrival));

  feed.deliver(sampleReminder, "sound", "delivery-1");
  expect(arrivals).toEqual(["sound"]);
  // The server sends the same delivery again: no second call.
  feed.deliver(sampleReminder, "sound", "delivery-1");
  // A change of the notification is no delivery.
  feed.change({ ...sampleReminder, title: "Changed" });
  expect(arrivals).toEqual(["sound"]);
  // A new delivery (for example after a snooze) is one again.
  feed.deliver(sampleReminder, "spoken", "delivery-2");
  expect(arrivals).toEqual(["sound", "spoken"]);
});
