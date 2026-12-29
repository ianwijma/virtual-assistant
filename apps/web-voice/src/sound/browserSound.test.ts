// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createBrowserSound, PLAYING_WAIT_MS } from "./browserSound";
import {
  MicrophoneError,
  type MicrophoneFailure,
  type OpenMicrophone,
  type SoundDevices,
} from "./soundDevices";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

const settle = () => vi.advanceTimersByTimeAsync(0);

/** A page with a call button, whose browser does what the test says. */
function setUp({ keepsMicrophone = false } = {}) {
  /** What went to the core, in order. */
  const sent: string[] = [];
  const listeners = new Map<string, (body: object, envelope: object) => void>();
  let lastId = 0;
  const bridge = {
    send(type: string, body: { muted?: boolean }) {
      sent.push(type === "call.mute" ? `${type} ${body.muted}` : type);
      return ++lastId;
    },
    on(type: string, listener: () => void) {
      listeners.set(type, listener);
      return () => listeners.delete(type);
    },
  } as unknown as Bridge;

  const browser = {
    failure: undefined as MicrophoneFailure | undefined,
    isPlaying: true,
    openCount: 0,
    openMicrophones: 0,
    isHeard: false,
    lose: () => {},
    bringBack: () => {},
  };
  const devices: SoundDevices = {
    async openMicrophone({ onLost, onBack }) {
      browser.openCount++;
      if (browser.failure) throw new MicrophoneError(browser.failure);
      browser.openMicrophones++;
      browser.lose = onLost;
      browser.bringBack = onBack;
      return {
        stream: {} as MediaStream,
        close: () => browser.openMicrophones--,
      } satisfies OpenMicrophone;
    },
    openOutput: () => ({
      corePort: {} as MessagePort,
      ready: Promise.resolve(),
      resume: () => {},
      isPlaying: () => browser.isPlaying,
      hear: (microphone) => {
        browser.isHeard = microphone !== undefined;
      },
      close: () => {},
    }),
  };
  const page = new EventTarget() as unknown as Document;
  const show = (state: DocumentVisibilityState) => {
    Object.assign(page, { visibilityState: state });
    page.dispatchEvent(new Event("visibilitychange"));
    return settle();
  };
  Object.assign(page, { visibilityState: "visible" });
  const sound = createBrowserSound({
    bridge,
    core: {
      join: () => sent.push("join"),
      leave: () => sent.push("leave"),
      microphoneQuiet: () => sent.push("quiet"),
    },
    devices,
    page,
    capabilities: {},
    keepsMicrophone,
  });
  return {
    sound,
    browser,
    show,
    /** What went out since the last look, without the capabilities. */
    news: () =>
      sent.splice(0).filter((what) => what !== "session.capabilities"),
    async startCall() {
      sound.bridge.send("call.start", { assistant: "jeff" });
      await settle();
    },
    say: (type: string, re?: number) => listeners.get(type)?.({}, { re }),
  };
}

test("a call opens the microphone at the touch, and lets go of it at its end", async () => {
  const { sound, browser, news, startCall } = setUp();
  expect(browser.openCount).toBe(0);
  await startCall();
  expect(browser.isHeard).toBe(true);
  expect(news()).toEqual(["call.start", "join"]);

  // The silence goes before the mute, so that the turn ends.
  sound.bridge.send("call.mute", { muted: true });
  expect(browser.isHeard).toBe(false);
  sound.bridge.send("call.mute", { muted: false });
  expect(browser.isHeard).toBe(true);
  expect(news()).toEqual(["quiet", "call.mute true", "call.mute false"]);

  sound.bridge.send("call.end", {});
  expect(browser.isHeard).toBe(false);
  expect(browser.openMicrophones).toBe(0);
});

test("a hidden page lets go of the microphone, and the call goes on when it is seen", async () => {
  const { sound, browser, news, startCall, show } = setUp();
  await startCall();
  news();
  await show("hidden");
  expect(browser.openMicrophones).toBe(0);
  expect(news()).toEqual(["quiet", "call.mute true"]);
  await show("visible");
  expect(browser.isHeard).toBe(true);
  expect(news()).toEqual(["call.mute false"]);

  // The person's own mute stays over it.
  sound.bridge.send("call.mute", { muted: true });
  news();
  await show("hidden");
  await show("visible");
  expect(browser.isHeard).toBe(false);
  expect(news()).toEqual([]);
});

test("a refused microphone is told, the call stays, and talking goes on once it is allowed", async () => {
  const { sound, browser, news, startCall } = setUp();
  browser.failure = "refused";
  await startCall();
  expect(sound.problem()).toBe("refused");
  expect(news()).toEqual(["call.start", "join", "quiet", "call.mute true"]);

  sound.tryAgain();
  await settle();
  expect(sound.problem()).toBe("refused");

  browser.failure = undefined;
  sound.tryAgain();
  await settle();
  expect(sound.problem()).toBeUndefined();
  expect(browser.isHeard).toBe(true);
  expect(news()).toEqual(["call.mute false"]);
});

test("a phone call takes the microphone, and gives it back", async () => {
  const { sound, browser, news, startCall } = setUp();
  await startCall();
  news();
  browser.lose();
  expect(sound.problem()).toBe("taken");
  expect(news()).toEqual(["quiet", "call.mute true"]);
  browser.bringBack();
  expect(sound.problem()).toBeUndefined();
  expect(news()).toEqual(["call.mute false"]);

  // It ended for good: a touch opens a new one.
  browser.lose();
  sound.tryAgain();
  await settle();
  expect(browser.isHeard).toBe(true);
  expect(browser.openMicrophones).toBe(1);
});

test("a call that is over lets go of the microphone, also one that is still being opened", async () => {
  for (const over of ["voice.closed", "session.connect_failed"]) {
    const { sound, browser, startCall, say } = setUp();
    await startCall();
    // The end of another call changes nothing.
    say("voice.closed", 99);
    expect(browser.openMicrophones).toBe(1);
    say(over, 1);
    expect(browser.openMicrophones).toBe(0);

    sound.bridge.send("call.start", { assistant: "jeff" });
    sound.bridge.send("call.end", {});
    await settle();
    expect(browser.openMicrophones).toBe(0);
  }
});

test("on an iPhone the microphone is kept until the page is hidden", async () => {
  const { sound, browser, startCall, show } = setUp({ keepsMicrophone: true });
  await startCall();
  sound.bridge.send("call.end", {});
  expect(browser.isHeard).toBe(false);
  await startCall();
  expect(browser.isHeard).toBe(true);
  expect(browser.openCount).toBe(1);
  sound.bridge.send("call.end", {});
  await show("hidden");
  expect(browser.openMicrophones).toBe(0);
});

test("a browser that does not play is told", async () => {
  const { sound, browser, startCall } = setUp();
  browser.isPlaying = false;
  await startCall();
  expect(sound.problem()).toBeUndefined();
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS);
  expect(sound.problem()).toBe("no_sound");
});
