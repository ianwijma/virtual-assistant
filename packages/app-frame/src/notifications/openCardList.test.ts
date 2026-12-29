import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { CARD_STAY_MS, createCardShelf } from "./cardShelf";
import { sampleReminder } from "./feed.fake";
import { openCardList } from "./openCardList";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

/** A shelf with one card, and a leave request that waits for an answer. */
function asked() {
  const shelf = createCardShelf();
  shelf.add(sampleReminder);
  let stop = () => {};
  let keepRecording = () => {};
  openCardList(shelf, (then, onDropped) => {
    stop = then;
    keepRecording = () => onDropped?.();
    return true;
  });
  return { shelf, stop, keepRecording };
}

test("the cards wait for Stop, and leave after the list is closed", () => {
  const { shelf, stop } = asked();
  vi.advanceTimersByTime(CARD_STAY_MS * 3);
  stop();
  expect(shelf.cards()).toHaveLength(1);
  expect(shelf.listOpen()).toBe(true);
  vi.advanceTimersByTime(CARD_STAY_MS * 3);
  expect(shelf.cards()).toHaveLength(1);
  shelf.setListOpen(false);
  expect(shelf.listOpen()).toBe(false);
  vi.advanceTimersByTime(CARD_STAY_MS);
  expect(shelf.cards()).toHaveLength(0);
});

test("keep recording leaves the list closed and lets the cards go", () => {
  const { shelf, keepRecording } = asked();
  vi.advanceTimersByTime(CARD_STAY_MS * 3);
  keepRecording();
  expect(shelf.listOpen()).toBe(false);
  vi.advanceTimersByTime(CARD_STAY_MS - 1);
  expect(shelf.cards()).toHaveLength(1);
  vi.advanceTimersByTime(1);
  expect(shelf.cards()).toHaveLength(0);
});

test("an ignored request holds nothing, and leaves a waiting one alone", () => {
  const shelf = createCardShelf();
  openCardList(shelf, () => false);
  expect(shelf.cardsHeld()).toBe(false);

  const first = asked();
  openCardList(first.shelf, () => false);
  expect(first.shelf.cardsHeld()).toBe(true);
  first.stop();
  expect(first.shelf.cardsHeld()).toBe(false);
  expect(first.shelf.listOpen()).toBe(true);
});
