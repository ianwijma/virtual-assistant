// @vitest-environment jsdom

import type { Bridge, HouseholdTimer } from "@heem/bridge";
import { act, renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { CARD_STAY_MS, createCardShelf, type SentItemCard } from "./cardShelf";
import { cardEntry } from "./NotificationCards";
import { ringingHere } from "./ringingTimers";
import { useSentItems } from "./useSentItems";

function timer(
  timerId: string,
  changes: Partial<HouseholdTimer> = {},
  what: Partial<HouseholdTimer["timer"]> = {},
): HouseholdTimer {
  return {
    timer: {
      timer_id: timerId,
      kind: "timer",
      label: timerId,
      set_on: "desktop",
      repeat_days: [],
      ...what,
    },
    state: "ringing",
    rang_due_at: 10,
    switched_on: true,
    ...changes,
  };
}

test("only what rings on this device has a card, the newest ring first", () => {
  const rings = ringingHere(
    [
      timer("pasta"),
      timer("tea", { rang_due_at: 20 }),
      timer("running", { state: "running", rang_due_at: undefined }),
      timer("on the phone", {}, { ring_on: "phone" }),
      timer("set on the phone", {}, { set_on: "phone", ring_on: "desktop" }),
      timer("reminder", {}, { kind: "reminder" }),
    ],
    "desktop",
  );
  expect(rings.map((ring) => [ring.timerId, ring.dueAt])).toEqual([
    ["tea", 20],
    ["pasta", 10],
    ["set on the phone", 10],
  ]);
  // Not signed in: nothing rings here.
  expect(ringingHere([timer("pasta")], undefined)).toEqual([]);
});

test("a sent item is a card with the name of its device, and one sound", async () => {
  let arrive: (body: unknown) => void = () => {};
  const bridge = {
    on: (_type: string, listener: (body: unknown) => void) => {
      arrive = listener;
      return () => {};
    },
    request: async () => ({
      type: "clipboard.send_targets",
      body: { send_targets: [{ device_id: "p1", device_name: "Phone" }] },
    }),
  } as unknown as Bridge;
  const shown: SentItemCard[] = [];
  const played = vi.fn();
  renderHook(() => useSentItems(bridge, (card) => shown.push(card), played));
  await act(async () => {
    arrive({ clipboard_item_id: "i1", from_device_id: "p1" });
    arrive({ clipboard_item_id: "i2", from_device_id: "gone" });
  });
  expect(shown.map((card) => cardEntry(card, card.arrived_at).text)).toEqual([
    "Phone sent you an item.",
    "Another device sent you an item.",
  ]);
  expect(played).toHaveBeenCalledTimes(2);
});

test("a card that comes while the computer is locked has its full time after", () => {
  vi.useFakeTimers();
  const shelf = createCardShelf();
  shelf.holdCards(true);
  shelf.add({
    notification_id: "sent-item-1",
    sending_device_name: "Phone",
    arrived_at: 0,
    needs_answer: false,
    section: "needs_attention",
  });
  vi.advanceTimersByTime(CARD_STAY_MS * 10);
  expect(shelf.cards()).toHaveLength(1);
  shelf.holdCards(false);
  vi.advanceTimersByTime(CARD_STAY_MS - 1);
  expect(shelf.cards()).toHaveLength(1);
  vi.advanceTimersByTime(1);
  expect(shelf.cards()).toHaveLength(0);
  vi.useRealTimers();
});
