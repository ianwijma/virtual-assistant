// @vitest-environment jsdom

import type { Bridge, HouseholdTimer } from "@heem/bridge";
import { act, renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { type CardDetail, hiddenLine } from "./cardDetail";
import { CARD_STAY_MS, createCardShelf, type SentItemCard } from "./cardShelf";
import { sampleQuestion } from "./feed.fake";
import { cardEntry } from "./NotificationCards";
import { ringingEntry, ringingHere } from "./ringingTimers";
import { NAME_WAIT_MS, useSentItems } from "./useSentItems";
import { useSignInEnded } from "./useSignInEnded";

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
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "clipboard.device_arrived") arrive = listener;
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

test("a sent item whose name never comes still has its card and sound", async () => {
  vi.useFakeTimers();
  let arrive: (body: unknown) => void = () => {};
  const bridge = {
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "clipboard.device_arrived") arrive = listener;
      return () => {};
    },
    // The connection dropped: nobody answers.
    request: () => new Promise(() => {}),
  } as unknown as Bridge;
  const shown: SentItemCard[] = [];
  const played = vi.fn();
  renderHook(() => useSentItems(bridge, (card) => shown.push(card), played));
  arrive({ clipboard_item_id: "i1", from_device_id: "p1" });
  await vi.advanceTimersByTimeAsync(NAME_WAIT_MS - 1);
  expect(shown).toHaveLength(0);
  await vi.advanceTimersByTimeAsync(1);
  expect(shown.map((card) => card.sending_device_name)).toEqual([
    "Another device",
  ]);
  expect(played).toHaveBeenCalledTimes(1);
  vi.useRealTimers();
});

test("the cards go when the sign-in is removed or somebody else signs in", () => {
  const heard = new Map<string, (body: unknown) => void>();
  const bridge = {
    on: (type: string, listener: (body: unknown) => void) => {
      heard.set(type, listener);
      return () => {};
    },
  } as unknown as Bridge;
  const shelf = createCardShelf();
  renderHook(() => useSignInEnded(bridge, shelf.clear));
  const ends = (type: string, body: unknown) => {
    shelf.add({ ...sampleQuestion });
    heard.get(type)?.(body);
    return shelf.cards().length === 0;
  };
  // A reconnect of the same device keeps them, and so does a broken welcome.
  expect(ends("session.welcome", { device: "desktop" })).toBe(false);
  expect(ends("session.welcome", {})).toBe(false);
  const unknown = {
    version: { major: 1, minor: 0 },
    server_version: "1",
    household_name: "Home",
  };
  expect(ends("session.welcome", unknown)).toBe(true);
  expect(ends("signin.granted", { device: "desktop" })).toBe(true);
});

test("while the screen is shared a card has no text of what it is about", () => {
  const read = (detail: CardDetail) => {
    const { title, text, state } = cardEntry(sampleQuestion, 0, detail);
    return [title, text, state];
  };
  expect(read("everything")).toEqual([
    "Assistant",
    "Add milk to the shopping list?",
    "asking",
  ]);
  expect(read("who")).toEqual(["Assistant", hiddenLine, "asking"]);
  expect(read("new_notification")).toEqual([
    "New notification",
    hiddenLine,
    undefined,
  ]);

  // The label of a timer is the person's own words. A click still works.
  const stop = vi.fn();
  const ring = {
    timerId: "t",
    kind: "timer",
    label: "Pills",
    dueAt: 1,
  } as const;
  const hidden = ringingEntry(ring, stop, "who");
  expect(hidden).toMatchObject({ title: "Timer", time: "Ringing" });
  expect(hidden.onClick).toBe(stop);
  expect(ringingEntry(ring, stop).title).toBe("Pills");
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
