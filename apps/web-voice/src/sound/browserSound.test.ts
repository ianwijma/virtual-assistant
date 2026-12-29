// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  ALLOWING_WAIT_MS,
  createBrowserSound,
  PLAYING_WAIT_MS,
} from "./browserSound";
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
    /** The browser asks the person, who does not answer. */
    isAsking: false,
    outputFails: false,
    hasNoAudio: false,
    portFails: false,
    joiningFails: false,
    closedOutputs: 0,
    /** How often what was not played yet was thrown away. */
    droppedSpeech: 0,
    isPlaying: true,
    /** The browser starts or stops playing by itself. */
    play: (_isPlaying: boolean) => {},
    openCount: 0,
    openMicrophones: 0,
    isHeard: false,
    lose: () => {},
    bringBack: () => {},
  };
  const devices: SoundDevices = {
    async openMicrophone({ onLost, onBack }) {
      browser.openCount++;
      if (browser.isAsking) return new Promise<never>(() => {});
      if (browser.failure) throw new MicrophoneError(browser.failure);
      browser.openMicrophones++;
      browser.lose = onLost;
      browser.bringBack = onBack;
      return {
        stream: {} as MediaStream,
        close: () => browser.openMicrophones--,
      } satisfies OpenMicrophone;
    },
    mayOpenMicrophone: () => browser.failure !== "no_certificate",
    openOutput(onChange) {
      if (browser.hasNoAudio) throw new Error("no audio context");
      browser.play = (isPlaying) => {
        browser.isPlaying = isPlaying;
        onChange();
      };
      return {
        ready: browser.outputFails
          ? Promise.reject(new Error("the worklet is not there"))
          : Promise.resolve(),
        openCorePort: () => {
          if (browser.portFails) throw new Error("no audio node");
          return {} as MessagePort;
        },
        closeCorePort: () => {
          browser.droppedSpeech++;
        },
        resume: () => {},
        isPlaying: () => browser.isPlaying,
        hear: (heard) => {
          if (heard && browser.joiningFails) throw new Error("other rates");
          browser.isHeard = heard !== undefined;
        },
        close: () => {
          browser.closedOutputs++;
        },
      };
    },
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
      listen: (listening) => sent.push(`listen ${listening ?? "no more"}`),
      microphoneQuiet: () => sent.push("quiet"),
    },
    devices,
    page,
    capabilities: {},
    keepsMicrophone,
  });
  const allNews = () =>
    sent.splice(0).filter((what) => what !== "session.capabilities");
  return {
    sound,
    browser,
    show,
    /** What went out since the last look, without the capabilities. */
    allNews,
    /** The same, also without what is only for the core's own worker. */
    news: () => allNews().filter((what) => !what.startsWith("listen")),
    async startCall() {
      sound.bridge.send("call.start", { assistant: "jeff" });
      await settle();
    },
    say: (type: string, re?: number) => listeners.get(type)?.({}, { re }),
  };
}

test("a call opens the microphone at the touch, and lets go of it at its end", async () => {
  const { sound, browser, allNews, startCall } = setUp();
  expect(browser.openCount).toBe(0);
  await startCall();
  expect(browser.isHeard).toBe(true);
  expect(allNews()).toEqual(["call.start", "join", "listen 1"]);

  // No frame comes after the silence, and the silence goes before the mute.
  sound.bridge.send("call.mute", { muted: true });
  expect(browser.isHeard).toBe(false);
  expect(allNews()).toEqual(["listen no more", "quiet", "call.mute true"]);
  sound.bridge.send("call.mute", { muted: false });
  expect(browser.isHeard).toBe(true);
  expect(allNews()).toEqual(["listen 2", "call.mute false"]);

  sound.bridge.send("call.end", {});
  // The assistant stops at once too, whatever the connection does.
  expect(allNews()).toEqual(["listen no more", "call.end", "leave"]);
  expect(browser.droppedSpeech).toBe(1);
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

test("the core has the speaker only while the browser plays", async () => {
  const { sound, browser, news, startCall } = setUp();
  browser.isPlaying = false;
  await startCall();
  expect(sound.problem()).toBeUndefined();
  expect(browser.isHeard).toBe(false);
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS);
  // The microphone goes the same way, so nobody is heard either.
  expect(sound.problem()).toBe("no_sound");
  expect(news()).toEqual(["call.start", "quiet", "call.mute true"]);

  browser.play(true);
  expect(sound.problem()).toBeUndefined();
  expect(browser.isHeard).toBe(true);
  expect(news()).toEqual(["join", "call.mute false"]);

  // A short break is none.
  browser.play(false);
  browser.play(true);
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS);
  expect(news()).toEqual([]);
  browser.play(false);
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS);
  expect(news()).toEqual(["leave", "quiet", "call.mute true"]);
  // It must not sound when the browser goes on, maybe after the call.
  expect(browser.droppedSpeech).toBe(1);
});

test("a browser that cannot play at all leaves no microphone open", async () => {
  for (const failing of ["outputFails", "portFails"] as const) {
    const { sound, browser, news, startCall } = setUp();
    browser[failing] = true;
    await startCall();
    expect(sound.problem()).toBe("no_sound");
    expect(browser.openMicrophones).toBe(0);
    expect(news()).toEqual(["call.start", "quiet", "call.mute true"]);
    browser[failing] = false;
    sound.tryAgain();
    await settle();
    expect(browser.isHeard).toBe(true);
  }
});

test("sound that Safari left silent for good is made anew at a touch", async () => {
  const { sound, browser, startCall } = setUp();
  await startCall();
  browser.play(false);
  // More changes do not put the notice off.
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS / 2);
  browser.play(false);
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS / 2);
  expect(sound.problem()).toBe("no_sound");
  browser.isPlaying = true;
  sound.tryAgain();
  await settle();
  expect(browser.closedOutputs).toBe(1);
  expect(sound.problem()).toBeUndefined();
  expect(browser.isHeard).toBe(true);
});

test("a microphone the browser cannot join is let go of, and told", async () => {
  const { sound, browser, news, startCall } = setUp();
  browser.joiningFails = true;
  await startCall();
  expect(sound.problem()).toBe("taken");
  expect(browser.openMicrophones).toBe(0);
  expect(news()).toEqual(["call.start", "join", "quiet", "call.mute true"]);
});

test("a page without a trusted certificate says so, also when it cannot play", async () => {
  for (const missing of ["outputFails", "hasNoAudio"] as const) {
    const { sound, browser, startCall } = setUp();
    browser.failure = "no_certificate";
    browser[missing] = true;
    await startCall();
    expect(sound.problem()).toBe("no_certificate");
  }
});

test("nothing opens any more once it is closed", async () => {
  const { sound, browser, startCall } = setUp();
  await startCall();
  sound.close();
  expect(browser.openMicrophones).toBe(0);
  sound.tryAgain();
  await startCall();
  expect(browser.openCount).toBe(1);
});

test("a question of the browser that nobody answers is told, and can be asked again", async () => {
  const { sound, browser, news, startCall } = setUp();
  browser.isAsking = true;
  await startCall();
  expect(sound.problem()).toBeUndefined();
  await vi.advanceTimersByTimeAsync(ALLOWING_WAIT_MS);
  expect(sound.problem()).toBe("refused");
  expect(news()).toEqual(["call.start", "join", "quiet", "call.mute true"]);
  browser.isAsking = false;
  sound.tryAgain();
  await settle();
  expect(sound.problem()).toBeUndefined();
  expect(browser.isHeard).toBe(true);
});
