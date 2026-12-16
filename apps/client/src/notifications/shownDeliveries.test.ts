import { expect, test } from "vitest";
import { createShownDeliveries } from "./shownDeliveries";

test("a delivery shown before a restart opens no second card; a new ring does", () => {
  const kept = new Map<string, string>();
  const storage = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => {
      kept.set(key, value);
    },
  };
  expect(createShownDeliveries(storage).firstTime("d1")).toBe(true);

  // The app restarts; the server sends the unconfirmed delivery again.
  const restarted = createShownDeliveries(storage);
  expect(restarted.firstTime("d1")).toBe(false);
  // The snooze ends: the same notification, a new delivery.
  expect(restarted.firstTime("d2")).toBe(true);

  // Kept until the server saved the receipt, also after many more deliveries.
  for (let n = 0; n < 1000; n += 1) restarted.firstTime(`many-${n}`);
  expect(createShownDeliveries(storage).firstTime("d1")).toBe(false);
  restarted.forget(["d1"]);
  expect(
    JSON.parse(kept.get("heem.notifications.shown-deliveries") ?? "[]"),
  ).not.toContain("d1");
  // Confirmed: nothing of it is kept, and its receipt is not sent again.
  expect(restarted.unconfirmed()).not.toContain("d1");
  expect(restarted.unconfirmed()).toContain("d2");
});
