// @vitest-environment jsdom

import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { fakeLocks } from "./fakeLocks";
import {
  createTabPlace,
  followPage,
  PLACE_WAIT_MS,
  type TabPlace,
} from "./tabPlace";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

const settle = () => vi.advanceTimersByTimeAsync(0);
const waited = () => vi.advanceTimersByTimeAsync(PLACE_WAIT_MS);
const where = (...tabs: TabPlace[]) => tabs.map((tab) => tab.get().at);

function turnOf(tab: TabPlace) {
  const place = tab.get();
  if (place.at !== "here") throw new Error(`the tab is ${place.at}`);
  return place.turn;
}

async function twoTabs() {
  const browser = fakeLocks();
  const older = createTabPlace(browser.tab("older"), "place");
  const newer = createTabPlace(browser.tab("newer"), "place");
  older.open();
  await settle();
  newer.open();
  await waited();
  return { browser, older, newer };
}

test("one tab has the place, and Use here moves it", async () => {
  const { older, newer } = await twoTabs();
  expect(where(older, newer)).toEqual(["here", "elsewhere"]);

  newer.takeHere();
  await settle();
  expect(where(older, newer)).toEqual(["elsewhere", "here"]);
  older.takeHere();
  await settle();
  expect(where(older, newer)).toEqual(["here", "elsewhere"]);

  // Both press at the same moment: one has it, and nothing goes back and forth.
  older.takeHere();
  newer.takeHere();
  await waited();
  expect(where(older, newer)).toEqual(["elsewhere", "here"]);
});

test("the core may hear that the copy was taken before or after the lock", async () => {
  const { older, newer } = await twoTabs();
  const turn = turnOf(older);
  older.lost(turn);
  expect(where(older)).toEqual(["elsewhere"]);
  // It let go of the lock too, so a new page gets it without asking.
  newer.takeHere();
  await settle();
  expect(where(older, newer)).toEqual(["elsewhere", "here"]);

  // Late news of an earlier turn says nothing about this one.
  older.takeHere();
  await settle();
  older.lost(turn);
  expect(where(older, newer)).toEqual(["here", "elsewhere"]);
});

test("a page that is going away is waited for, as on a reload", async () => {
  const browser = fakeLocks();
  const old = createTabPlace(browser.tab("old"), "place");
  old.open();
  await settle();
  const reloaded = createTabPlace(browser.tab("reloaded"), "place");
  const seen: string[] = [];
  reloaded.subscribe(() => seen.push(reloaded.get().at));
  reloaded.open();
  await vi.advanceTimersByTimeAsync(PLACE_WAIT_MS / 2);
  old.leave();
  await settle();
  expect(seen).toEqual(["asking", "here"]);
});

test("a page that wakes up shows nothing until it has looked", async () => {
  const { browser, older, newer } = await twoTabs();
  const seen: unknown[] = [];
  older.subscribe(() => seen.push(older.get()));

  await older.wake(true);
  expect(seen).toMatchObject([
    { at: "here", isSure: false },
    { at: "here", isSure: true },
  ]);

  // Paused: the other tab takes the place, and this one is not told.
  browser.pause("older");
  newer.takeHere();
  await settle();
  seen.length = 0;
  await older.wake(true);
  expect(seen).toMatchObject([{ isSure: false }, { at: "elsewhere" }]);
});

test("a page in the back/forward cache holds nothing and asks again", async () => {
  const browser = fakeLocks();
  const first = createTabPlace(browser.tab("first"), "place");
  const stop = followPage(first);
  await settle();
  const turn = turnOf(first);
  const cached = (type: string) =>
    window.dispatchEvent(
      new PageTransitionEvent(type, { persisted: true } as never),
    );

  cached("pagehide");
  await settle();
  expect(browser.holder("place")).toBeUndefined();
  cached("pageshow");
  await settle();
  expect(turnOf(first)).toBeGreaterThan(turn);

  // One that lost its place does not take it back by itself.
  const second = createTabPlace(browser.tab("second"), "place");
  second.takeHere();
  await settle();
  cached("pagehide");
  second.leave();
  cached("pageshow");
  await waited();
  expect(where(first)).toEqual(["elsewhere"]);
  stop();
});

test("a browser without Web Locks leaves it to the saved copy", async () => {
  const tab = createTabPlace(undefined, "place");
  tab.open();
  const turn = turnOf(tab);
  await tab.wake(true);
  expect(tab.get()).toMatchObject({ at: "here", isSure: true });
  tab.lost(turn);
  expect(where(tab)).toEqual(["elsewhere"]);
  tab.takeHere();
  expect(turnOf(tab)).toBeGreaterThan(turn);
});
