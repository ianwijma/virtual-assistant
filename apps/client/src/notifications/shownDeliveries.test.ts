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
});
