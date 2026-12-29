import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { CARD_STAY_MS, createCardShelf } from "./cardShelf";
import {
  fakeNotificationFeed,
  sampleQuestion,
  sampleReminder,
} from "./feed.fake";
import { createNotificationHistory } from "./history";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

function wired() {
  const feed = fakeNotificationFeed();
  const shelf = createCardShelf();
  const history = createNotificationHistory();
  feed.onDelivered(({ notification }) => {
    history.add(notification);
    shelf.add(notification);
  });
  feed.onRemoved(({ notification_id }) => {
    history.remove(notification_id);
    shelf.dismiss(notification_id);
  });
  return { feed, shelf, history };
}

test("a card leaves after 8 s and stays in the history", () => {
  const { feed, shelf, history } = wired();
  feed.deliver(sampleReminder);
  expect(shelf.cards()).toHaveLength(1);
  vi.advanceTimersByTime(CARD_STAY_MS - 1);
  expect(shelf.cards()).toHaveLength(1);
  vi.advanceTimersByTime(1);
  expect(shelf.cards()).toHaveLength(0);
  expect(history.all()).toHaveLength(1);
});

test("a card that needs an answer stays", () => {
  const { feed, shelf } = wired();
  feed.deliver(sampleQuestion);
  vi.advanceTimersByTime(CARD_STAY_MS * 5);
  expect(shelf.cards()).toHaveLength(1);
});

test("no card leaves while the list is open; each gets 8 s after it closes", () => {
  const { feed, shelf } = wired();
  feed.deliver(sampleReminder);
  vi.advanceTimersByTime(5000);
  shelf.setListOpen(true);
  vi.advanceTimersByTime(CARD_STAY_MS * 3);
  expect(shelf.cards()).toHaveLength(1);
  shelf.setListOpen(false);
  vi.advanceTimersByTime(CARD_STAY_MS - 1);
  expect(shelf.cards()).toHaveLength(1);
  vi.advanceTimersByTime(1);
  expect(shelf.cards()).toHaveLength(0);
});

test("the list does not open with no cards, and closes with the last one", () => {
  const { feed, shelf } = wired();
  shelf.setListOpen(true);
  expect(shelf.listOpen()).toBe(false);
  feed.deliver(sampleReminder);
  shelf.setListOpen(true);
  feed.remove(sampleReminder.notification_id);
  expect(shelf.listOpen()).toBe(false);
});

test("the newest card is first, and dismiss removes one", () => {
  const { feed, shelf } = wired();
  feed.deliver(sampleReminder);
  feed.deliver(sampleQuestion);
  expect(shelf.cards().map((c) => c.notification_id)).toEqual([
    sampleQuestion.notification_id,
    sampleReminder.notification_id,
  ]);
  shelf.dismiss(sampleQuestion.notification_id);
  expect(shelf.cards()).toHaveLength(1);
});

test("a settled change dismisses the card, and an unseen change is listed", () => {
  const { feed, shelf, history } = wired();
  feed.onChanged(({ notification }) => {
    history.update(notification);
    shelf.update(notification);
  });
  feed.deliver(sampleQuestion);
  feed.change({ ...sampleQuestion, section: "settled" });
  expect(shelf.cards()).toHaveLength(0);
  expect(history.all()[0]?.section).toBe("settled");
  feed.change(sampleReminder);
  expect(history.all()).toHaveLength(2);
  expect(shelf.cards()).toHaveLength(0);
});

test("an ordinary update keeps the card's timer, and an unseen change is placed by arrival", () => {
  const shelf = createCardShelf();
  shelf.add(sampleReminder);
  vi.advanceTimersByTime(7000);
  shelf.update({ ...sampleReminder, title: "changed" });
  vi.advanceTimersByTime(1000);
  expect(shelf.cards()).toHaveLength(0);

  const history = createNotificationHistory();
  history.add({ ...sampleQuestion, arrived_at: 2000 });
  history.update({ ...sampleReminder, arrived_at: 1000 });
  expect(history.all().map((n) => n.notification_id)).toEqual([
    sampleQuestion.notification_id,
    sampleReminder.notification_id,
  ]);
});

test("a removed notification takes its card and history entry away", () => {
  const { feed, shelf, history } = wired();
  feed.deliver(sampleQuestion);
  feed.remove(sampleQuestion.notification_id);
  expect(shelf.cards()).toHaveLength(0);
  expect(history.all()).toHaveLength(0);
});
