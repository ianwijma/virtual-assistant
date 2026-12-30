// @vitest-environment jsdom

import type {
  Bridge,
  DeviceTimerRing,
  NotificationChanged,
  NotificationDelivered,
} from "@heem/bridge";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  createRingPlayer,
  LOOK_EVERY_MS,
  RING_ANSWER,
  STILL_MS,
  TRY_AGAIN_MS,
} from "../sound/ringPlayer";
import type { RingSpeaker } from "../sound/ringSpeaker";
import { createTimerRinging, SOUNDS_FOR_MS } from "./timerRinging";

const NOW = 1_800_000_000_000;

beforeEach(() => {
  vi.useFakeTimers({ now: NOW });
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const see = (state: DocumentVisibilityState) => {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(state);
  document.dispatchEvent(new Event("visibilitychange"));
};

/** A page whose browser plays when it is asked to, unless it is blocked. */
async function setUp({
  isBlocked = false,
  setUpAs = "household" as "household" | "personal",
} = {}) {
  see("visible");
  const browser = {
    isBlocked,
    isRunning: false,
    hasAlarm: false,
    clock: 0,
    /** How often it was asked to play. */
    resumes: 0,
  };
  const isPlaying = () => browser.isRunning && !browser.isBlocked;
  setInterval(() => {
    if (isPlaying()) browser.clock++;
  }, 10);
  const speaker: RingSpeaker = {
    load: async () => {},
    // A browser may say that it runs while nothing is heard.
    isRunning: () => browser.isRunning,
    isInterrupted: () => false,
    time: () => browser.clock,
    resume: () => {
      browser.resumes++;
      browser.isRunning = true;
    },
    pause: () => {
      browser.isRunning = false;
    },
    startAlarm: () => {
      browser.hasAlarm = true;
    },
    stopAlarm: () => {
      browser.hasAlarm = false;
    },
    // A new one is made for the next try.
    close: () => {
      browser.isRunning = false;
      browser.hasAlarm = false;
    },
  };
  const place = { isHere: true, asks: 0, tell: [] as (() => void)[] };
  const placeOfTab = {
    has: async () => {
      place.asks++;
      return place.isHere;
    },
    isSure: () => place.isHere && document.visibilityState === "visible",
    isHere: () => place.isHere,
    subscribe: (listener: () => void) => {
      place.tell.push(listener);
      return () => {};
    },
  };
  const sent: [type: string, body: object][] = [];
  const listeners = new Map<string, (body: object) => void>();
  const bridge = {
    send: (type: string, body: object) => void sent.push([type, body]),
    request: async () => ({}),
    on: (type: string, listener: (body: object) => void) => {
      listeners.set(type, listener);
      return () => {};
    },
  } as unknown as Bridge;
  let deliver: (delivered: NotificationDelivered) => void = () => {};
  let change: (changed: NotificationChanged) => void = () => {};
  const system: string[] = [];
  const player = createRingPlayer({
    openSpeaker: () => speaker,
    page: document,
    place: placeOfTab,
  });
  const ringing = createTimerRinging({
    bridge,
    feed: {
      onDelivered: (handler) => {
        deliver = handler;
        return () => {};
      },
      onChanged: (handler) => {
        change = handler;
        return () => {};
      },
      onRemoved: () => () => {},
    },
    player,
    page: document,
    place: placeOfTab,
    systemNotifications: {
      showRing: ({ title }) => void system.push(`shows ${title}`),
      takeDownRing: () => void system.push("takes down"),
      takeDownOldRings: (ids) => void system.push(`keeps ${ids.length}`),
    },
  });
  ringing.follow(setUpAs);
  const connect = () => listeners.get("session.welcome")?.({ device: "d1" });
  connect();
  // The first try, without a touch.
  await wait(STILL_MS + LOOK_EVERY_MS);
  return {
    ringing,
    connect,
    disconnect: () => listeners.get("session.connect_failed")?.({}),
    browser,
    place,
    player,
    system,
    isHeard: () => browser.hasAlarm && isPlaying(),
    copyHas: (...rings: DeviceTimerRing[]) =>
      listeners.get("device_copy.timer_rings")?.({
        rings,
        has_timer_to_ring: true,
      }),
    deliver: (delivered: NotificationDelivered) => deliver(delivered),
    change: (changed: NotificationChanged) => change(changed),
    losePlace() {
      place.isHere = false;
      for (const listener of place.tell) listener();
    },
    async touch(target: EventTarget = document.body) {
      target.dispatchEvent(new Event("click", { bubbles: true }));
      await wait(2 * LOOK_EVERY_MS);
    },
    /** What the core was told that sounds, each time. */
    sounding: () =>
      sent
        .filter(([type]) => type === "device_copy.timers_sounding")
        .map(([, body]) => body),
    answers: () =>
      sent.filter(([type]) => type !== "device_copy.timers_sounding"),
  };
}

/** Due right now, unless the test says otherwise. */
const wakeUp = (changed: Partial<DeviceTimerRing> = {}): DeviceTimerRing => ({
  timer_id: "wake",
  timer_kind: "alarm",
  label: "Wake up",
  due_at: Date.now(),
  minute_of_day: 7 * 60,
  due_since: Date.now(),
  ring_state: "due",
  ...changed,
});

const pasta = { timer_id: "pasta", due_at: NOW - 10_000 };
const ofHall = (
  changed: Partial<NotificationDelivered> = {},
): NotificationDelivered => ({
  delivery_id: "first",
  arrival: "sound" as const,
  owner_only: false,
  notification: {
    notification_id: "n1",
    owner: { type: "household" as const },
    kind: "timer" as const,
    source_name: "timers",
    title: "Pasta",
    body: "Time is up",
    arrived_at: Date.now(),
    section: "needs_attention" as const,
    needs_answer: false,
    seen_by: [],
    waiting_for_source: false,
    timer_ring: pasta,
  },
  ...changed,
});

test("a ring is told as heard only once the browser really plays, and for five minutes", async () => {
  const page = await setUp();
  expect(page.browser.isRunning, "while nothing rings").toBe(false);
  const ring = wakeUp();
  page.copyHas(ring);
  expect(page.sounding()).toEqual([]);
  await wait(2 * LOOK_EVERY_MS);
  expect(page.isHeard()).toBe(true);
  const [{ sounding_rings }] = page.sounding() as [
    { sounding_rings: { sounding_since: number }[] },
  ];
  expect(sounding_rings).toEqual([
    {
      timer_id: "wake",
      due_at: ring.due_at,
      sounding_since: expect.any(Number),
    },
  ]);
  expect(sounding_rings[0]?.sounding_since).toBeGreaterThanOrEqual(
    ring.due_since,
  );

  page.copyHas({ ...ring, ring_state: "ringing", rang_at: Date.now() });
  await wait(SOUNDS_FOR_MS + 1000);
  expect(page.browser.isRunning).toBe(false);
  expect(page.sounding()).toHaveLength(2);
  expect(page.sounding().at(-1)).toEqual({ sounding_rings: [] });
  // Its card stays.
  expect(page.ringing.get().rings).toMatchObject([
    { time: "07:00", isMissed: false, needsTouch: false },
  ]);
});

test("a browser that wants a touch says so beforehand, and rings after one", async () => {
  const page = await setUp({ isBlocked: true });
  page.copyHas();
  expect(page.ringing.get().needsTouchFirst).toBe(true);
  page.copyHas(wakeUp());
  expect(page.ringing.get()).toEqual({ rings: [], needsTouchFirst: false });
  await wait(2 * STILL_MS);
  expect(page.sounding()).toEqual([]);
  expect(page.ringing.get().rings).toMatchObject([{ needsTouch: true }]);

  page.browser.isBlocked = false;
  await page.touch();
  expect(page.isHeard()).toBe(true);
  expect(page.sounding()).toHaveLength(1);
  expect(page.ringing.get().rings).toMatchObject([{ needsTouch: false }]);
});

test("Stop on a ring that nobody heard stops it without a sound", async () => {
  const page = await setUp({ isBlocked: true });
  const ring = wakeUp({ due_since: Date.now() - 20_000, ring_state: "missed" });
  page.copyHas(ring);
  await wait(STILL_MS);
  const [shown] = page.ringing.get().rings;
  expect(shown?.isMissed).toBe(true);
  page.browser.isBlocked = false;
  const stop = document.body.appendChild(document.createElement("button"));
  stop.setAttribute(RING_ANSWER, "");
  stop.addEventListener("click", () => {
    // A browser may let what waited for a touch play by this one.
    expect(page.isHeard()).toBe(false);
    page.ringing.stop(shown?.ringKey ?? "");
  });
  await page.touch(stop);
  stop.remove();
  expect(page.answers()).toEqual([
    ["device_copy.timer_stop", { timer_id: "wake", due_at: ring.due_at }],
  ]);
  expect(page.browser.hasAlarm).toBe(false);
  expect(page.sounding()).toEqual([]);
  expect(page.ringing.get().rings).toEqual([]);
});

test("it is silent at once when the tab loses its place", async () => {
  const page = await setUp();
  page.copyHas(wakeUp());
  await wait(2 * LOOK_EVERY_MS);
  expect(page.isHeard()).toBe(true);
  page.losePlace();
  expect(page.isHeard()).toBe(false);
  expect(page.sounding().at(-1)).toEqual({ sounding_rings: [] });
});

test("a ring of home sounds only when it is delivered here, and is answered there", async () => {
  const page = await setUp();
  const delivered = ofHall();
  const { notification } = delivered;
  // It rings on another device, or is only shown here.
  page.change({ notification, delivery_id: "listed" });
  page.deliver(ofHall({ arrival: "silent", delivery_id: "shown" }));
  await wait(STILL_MS);
  expect(page.ringing.get().rings).toEqual([]);

  page.deliver(delivered);
  await wait(2 * LOOK_EVERY_MS);
  expect(page.isHeard()).toBe(true);
  // The core knows nothing of it.
  expect(page.sounding()).toEqual([]);

  // The same occurrence in the copy of this page is the same ring.
  page.copyHas(wakeUp({ ...pasta, label: "Pasta" }));
  await wait(2 * LOOK_EVERY_MS);
  expect(page.ringing.get().rings).toHaveLength(1);
  page.copyHas();

  page.ringing.snooze(page.ringing.get().rings[0]?.ringKey ?? "");
  expect(page.answers()).toEqual([
    [
      "notifications.acted",
      {
        notification_id: "n1",
        // Without a time home takes the next morning.
        action: { type: "snooze", until: Date.now() + 10 * 60_000 },
        acted_at: Date.now(),
      },
    ],
  ]);
  expect(page.isHeard()).toBe(false);
  // The same delivery once more changes nothing. After the snooze it is a new one.
  page.deliver(delivered);
  expect(page.ringing.get().rings).toEqual([]);
  page.deliver(ofHall({ delivery_id: "second" }));
  expect(page.ringing.get().rings).toHaveLength(1);
  page.change({
    notification: { ...notification, section: "settled" },
    delivery_id: "settled",
  });
  expect(page.ringing.get().rings).toEqual([]);
});

test("after an interruption it rings again by itself, without asking all the time", async () => {
  const page = await setUp();
  page.copyHas(wakeUp());
  await wait(2 * LOOK_EVERY_MS);
  page.copyHas(wakeUp({ ring_state: "ringing", rang_at: Date.now() }));
  await wait(LOOK_EVERY_MS);
  expect(page.isHeard()).toBe(true);

  // The assistant of an iPad speaks: the clock stands still.
  page.browser.isBlocked = true;
  const { resumes } = page.browser;
  await wait(60_000);
  expect(page.sounding().at(-1)).toEqual({ sounding_rings: [] });
  expect(page.ringing.get().rings).toMatchObject([{ needsTouch: true }]);
  const asked = page.browser.resumes - resumes;
  expect(asked).toBeGreaterThan(5);
  expect(asked).toBeLessThanOrEqual(60_000 / TRY_AGAIN_MS);

  page.browser.isBlocked = false;
  await wait(TRY_AGAIN_MS + STILL_MS);
  expect(page.isHeard()).toBe(true);
  expect(page.sounding().at(-1)).not.toEqual({ sounding_rings: [] });
  expect(page.ringing.get().rings).toMatchObject([{ needsTouch: false }]);
});

test("an answer without a connection goes to home once it is back, and only once", async () => {
  const page = await setUp();
  const answerWithout = (id: string, how: "stop" | "snooze") => {
    const delivered = ofHall({ delivery_id: id });
    page.deliver({
      ...delivered,
      notification: { ...delivered.notification, notification_id: id },
    });
    page.ringing[how](page.ringing.get().rings[0]?.ringKey ?? "");
    return delivered.notification;
  };
  page.disconnect();
  const pressedAt = Date.now();
  answerWithout("stopped", "stop");
  answerWithout("snoozed", "snooze");
  const notification = answerWithout("settled", "stop");
  expect(page.answers()).toEqual([]);
  expect(page.ringing.get().rings).toEqual([]);
  page.change({
    notification: {
      ...notification,
      notification_id: "settled",
      section: "settled",
    },
    delivery_id: "changed",
  });

  // Longer than the snooze lasts: there is nothing left to put off.
  await wait(11 * 60_000);
  page.connect();
  page.connect();
  expect(page.answers()).toEqual([
    [
      "notifications.acted",
      {
        notification_id: "stopped",
        action: { type: "acknowledge" },
        acted_at: pressedAt,
      },
    ],
  ]);
});

test("out of view it rings only once the browser says that the tab has the place", async () => {
  const page = await setUp({ setUpAs: "personal" });
  expect(page.player.canRingNow()).toBe(true);
  see("hidden");
  expect(page.player.canRingNow(), "it is no promise").toBe(false);
  page.place.isHere = true;
  page.copyHas(wakeUp());
  expect(page.isHeard()).toBe(false);
  await wait(2 * LOOK_EVERY_MS);
  expect(page.isHeard()).toBe(true);
  expect(page.sounding()).toHaveLength(1);
  expect(page.player.canRingNow()).toBe(false);

  // Paused by the browser: another tab took the place, and nobody told this one.
  const { asks } = page.place;
  vi.setSystemTime(Date.now() + 60_000);
  await wait(LOOK_EVERY_MS);
  expect(page.place.asks).toBe(asks + 1);
  expect(page.isHeard()).toBe(true);
  page.place.isHere = false;
  vi.setSystemTime(Date.now() + 60_000);
  await wait(LOOK_EVERY_MS);
  expect(page.isHeard()).toBe(false);
});

test("a personal page out of view has the browser show a ring once, until it ends", async () => {
  const page = await setUp({ setUpAs: "personal" });
  see("hidden");
  page.copyHas(wakeUp());
  await wait(3 * STILL_MS);
  // First what an earlier page left there goes.
  expect(page.system.splice(0, 1)).toEqual(["keeps 0"]);
  expect(page.system).toEqual(["shows Wake up"]);
  see("visible");
  page.copyHas();
  expect(page.system).toEqual(["shows Wake up", "takes down"]);
});
