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

test("a tab that loses the lock while nobody holds it asks again by itself", async () => {
  const browser = fakeLocks();
  const tab = createTabPlace(browser.tab("tab"), "place");
  // A slow reload: the grant comes after the wait ran out. Until then the lock
  // is this tab's own, so it waits once more.
  browser.delayNextGrant(PLACE_WAIT_MS * 1.5);
  tab.open();
  await waited();
  expect(where(tab)).toEqual(["asking"]);
  await waited();
  const turn = turnOf(tab);

  browser.letGo("place");
  await settle();
  expect(turnOf(tab)).toBeGreaterThan(turn);
  expect(browser.holder("place")).toBe("tab");

  // The same, when this tab hears first that its copy was taken.
  const second = turnOf(tab);
  browser.pause("tab");
  browser.letGo("place");
  await tab.lost(second);
  await settle();
  expect(turnOf(tab)).toBeGreaterThan(second);
  expect(browser.holder("place")).toBe("tab");
});

test.each([
  ["and the tab hears that", false],
  // Only the look at who holds the lock tells it.
  ["and the tab hears nothing", true],
])(
  "a grant that was stolen before its turn starts no core, %s",
  async (_, isPaused) => {
    const { browser, older, newer } = await twoTabs();
    newer.takeHere();
    await settle();
    if (isPaused) browser.pause("older");
    const seen: string[] = [];
    older.subscribe(() => seen.push(older.get().at));

    older.takeHere();
    newer.takeHere();
    await settle();
    expect(seen).not.toContain("here");
    expect(where(older, newer)).toEqual(["elsewhere", "here"]);
  },
);

test("a copy taken from the tab with the lock is taken back, but not for ever", async () => {
  const { browser, older, newer } = await twoTabs();
  const turn = turnOf(older);
  await older.lost(turn);
  expect(turnOf(older)).toBeGreaterThan(turn);
  // Late news of an earlier turn says nothing about this one.
  const second = turnOf(older);
  await older.lost(turn);
  expect(turnOf(older)).toBe(second);

  await older.lost(second);
  await older.lost(turnOf(older));
  expect(where(older)).toEqual(["elsewhere"]);
  await settle();
  expect(browser.holder("place")).toBeUndefined();

  // Without the lock the other tab has it.
  older.takeHere();
  await settle();
  browser.pause("older");
  newer.takeHere();
  await settle();
  await older.lost(turnOf(older));
  expect(where(older, newer)).toEqual(["elsewhere", "here"]);
});

test("a core that broke while the page looked keeps its message", async () => {
  const { older } = await twoTabs();
  const look = older.wake(true);
  older.free(turnOf(older));
  await look;
  expect(older.get()).toMatchObject({ at: "here", isSure: true });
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
  await settle();
  expect(seen).toMatchObject([
    { isSure: false },
    { at: "asking" },
    { at: "elsewhere" },
  ]);
});

test("a paused tab that lost its place finds that out when it asks", async () => {
  const { browser, older, newer } = await twoTabs();
  const turn = turnOf(older);
  expect(await older.has(turn)).toBe(true);
  browser.pause("older");
  newer.takeHere();
  await settle();
  expect(where(older)).toEqual(["here"]);
  expect(await older.has(turn)).toBe(false);
  expect(await newer.has(turnOf(newer))).toBe(true);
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
