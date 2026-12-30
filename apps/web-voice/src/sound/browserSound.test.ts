// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import type { Recorded, TakeKind } from "@heem/bridge/core-sound";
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
  /** What home was told that the browser can do, each time. */
  const capabilities: object[] = [];
  const listeners = new Map<string, (body: object, envelope: object) => void>();
  let lastId = 0;
  const bridge = {
    send(type: string, body: { muted?: boolean; capabilities?: object }) {
      if (body.capabilities) capabilities.push(body.capabilities);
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
    /** It opens the microphone without asking the person. */
    isAllowed: false,
    /** The person answers after all. */
    allow: () => {},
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
      if (browser.isAsking) {
        await new Promise<void>((resolve) => {
          browser.allow = resolve;
        });
      }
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
    isMicrophoneAllowed: async () => browser.isAllowed,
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
  let tellRecorded: (recorded: Recorded) => void = () => {};
  const ringPlayer = { canRing: false, tell: () => {} };
  const sound = createBrowserSound({
    bridge,
    core: {
      join: () => sent.push("join"),
      leave: () => sent.push("leave"),
      listen: (listening, listensFor) =>
        sent.push(
          listening === undefined
            ? "listen no more"
            : `listen ${listening}${listensFor === "wake_word" ? " for the wake word" : ""}`,
        ),
      microphoneQuiet: () => sent.push("quiet"),
      startTake: (listening, kind) => sent.push(`take ${listening} ${kind}`),
      endRecording: () => sent.push("recording over"),
      onRecorded: (listener) => {
        tellRecorded = listener;
        return () => {};
      },
    },
    devices,
    page,
    place: { isSure: () => true, subscribe: () => () => {} },
    capabilities: {},
    ringPlayer: {
      canRingNow: () => ringPlayer.canRing,
      subscribe: (listener) => {
        ringPlayer.tell = listener;
        return () => {};
      },
    },
    keepsMicrophone,
  });
  const allNews = () =>
    sent.splice(0).filter((what) => what !== "session.capabilities");
  /** What the recorder heard. */
  const recorded: unknown[] = [];
  return {
    sound,
    sent,
    capabilities,
    ringPlayer,
    recorded,
    recordedByCore: (what: Recorded) => tellRecorded(what),
    async startTake(kind: TakeKind = "sentence") {
      sound.startTake(kind, {
        onRecorded: (what) => recorded.push(what),
        onPaused: () => recorded.push("paused"),
        onFailed: (problem) => recorded.push(problem),
        onAllowed: () => recorded.push("allowed"),
      });
      await settle();
    },
    browser,
    show,
    /** What went out since the last look, without the capabilities. */
    allNews,
    /** The same, also without what is only for the core's own worker. */
    news: () => allNews().filter((what) => !what.startsWith("listen")),
    async startCall() {
      const id = sound.bridge.send("call.start", { assistant: "jeff" });
      await settle();
      return id;
    },
    say: (type: string, re?: number) => listeners.get(type)?.({}, { re }),
    /** Home has this browser signed in, on a new connection. */
    connect() {
      listeners.get("session.welcome")?.({ device: "d1" }, {});
      return settle();
    },
    touch: (how = "click") => {
      page.dispatchEvent(new Event(how));
      return settle();
    },
  };
}

/** A page of a person who switched the wake word on, and what the browser allows. */
async function setUpListening(isAllowed: boolean, isPlaying = true) {
  const set = setUp();
  Object.assign(set.browser, { isAllowed, isPlaying });
  set.sound.setWakeWord(true, false);
  await set.connect();
  return set;
}

test("that an alarm would be heard goes to home with the rest, also on a new connection", async () => {
  const set = setUp();
  const { capabilities, ringPlayer, connect } = set;
  ringPlayer.canRing = true;
  ringPlayer.tell();
  expect(capabilities, "without home").toEqual([]);
  await connect();
  expect(capabilities).toEqual([{ can_ring_now: true }]);
  await set.startCall();
  const inCall = { microphone: true, speaker: true, can_ring_now: true };
  expect(capabilities.at(-1)).toEqual(inCall);

  // A recording changes nothing of the sound, but this still counts.
  set.say("session.connect_failed");
  await connect();
  expect(capabilities.at(-1)).toEqual({ can_ring_now: true });
  await set.startTake();
  ringPlayer.canRing = false;
  ringPlayer.tell();
  expect(capabilities.at(-1)).toEqual({});
});

test("the wake word is heard without a call, and not while the page is hidden or switched off", async () => {
  const { sound, browser, allNews, sent, show } = await setUpListening(true);
  expect(sent).toContain("session.capabilities");
  expect(allNews()).toEqual(["join", "listen 1 for the wake word"]);
  expect(sound.hearsWakeWord()).toBe(true);
  expect(sound.wakeWordProblem()).toBeUndefined();

  await show("hidden");
  // The silence ends the turn of what was said. No mute: it is no call.
  expect(allNews()).toEqual(["listen no more", "quiet"]);
  expect(browser.openMicrophones).toBe(0);
  expect(sound.hearsWakeWord()).toBe(false);
  await show("visible");
  expect(allNews()).toEqual(["listen 2 for the wake word"]);

  sound.setWakeWord(false, true);
  expect(allNews()).toEqual(["listen no more", "quiet", "leave"]);
  expect(browser.openMicrophones).toBe(0);
  await show("visible");
  expect(browser.openMicrophones).toBe(0);
});

test("a call takes the microphone from the wake word, and its end gives it back", async () => {
  const { sound, browser, allNews, startCall, say } =
    await setUpListening(true);
  allNews();
  await startCall();
  expect(allNews()).toEqual(["call.start", "listen no more", "listen 2"]);
  sound.bridge.send("call.end", {});
  // What the assistant said stops at once, and stays away until home has ended it.
  expect(allNews()).toEqual(["listen no more", "call.end", "leave"]);
  expect(browser.droppedSpeech).toBe(1);
  expect(browser.openMicrophones).toBe(1);
  say("voice.closed", 1);
  expect(allNews()).toEqual(["join", "listen 3 for the wake word"]);
  expect(browser.openCount).toBe(1);

  // Home ended the call itself.
  const call = await startCall();
  expect(sound.hearsWakeWord()).toBe(false);
  say("voice.closed", call);
  expect(sound.hearsWakeWord()).toBe(true);
  expect(browser.openCount).toBe(1);
});

test("a recording goes before the wake word", async () => {
  const { sound, allNews, startTake } = await setUpListening(true);
  allNews();
  await startTake();
  expect(allNews()).toEqual(["listen no more", "quiet", "take 2 sentence"]);
  sound.endRecording();
  expect(allNews()).toEqual(["recording over", "listen 3 for the wake word"]);
});

test("Mute and End work in a conversation that the wake word started", async () => {
  const { sound, allNews, say } = await setUpListening(true);
  allNews();
  sound.bridge.send("call.mute", { muted: true });
  expect(allNews()).toEqual(["listen no more", "quiet", "call.mute true"]);
  expect(sound.wakeWordProblem()).toBeUndefined();
  // The mute ends with the conversation.
  say("voice.closed");
  expect(allNews()).toEqual(["listen 2 for the wake word"]);

  sound.bridge.send("call.mute", { muted: true });
  sound.bridge.send("call.mute", { muted: false });
  allNews();
  sound.bridge.send("call.end", {});
  expect(allNews()).toEqual(["call.end", "listen no more", "quiet", "leave"]);
  say("voice.closed");
  expect(sound.hearsWakeWord()).toBe(true);
});

test("without home nobody listens, and it goes on once home is back", async () => {
  const { sound, browser, say, connect, allNews } = await setUpListening(true);
  say("session.connect_failed");
  expect(browser.openMicrophones).toBe(0);
  expect(sound.wakeWordProblem()).toBeUndefined();
  allNews();
  await connect();
  expect(allNews()).toEqual(["join", "listen 2 for the wake word"]);
  // Also when the page hears of the new connection only.
  await connect();
  expect(allNews()).toContain("listen 3 for the wake word");
});

test("a browser that may ask the person waits for a touch, anywhere", async () => {
  for (const how of ["click", "touchend", "keydown"]) {
    const { sound, browser, touch } = await setUpListening(false);
    expect(browser.openCount).toBe(0);
    expect(sound.wakeWordProblem()).toBe("needs_touch");
    await touch(how);
    expect(sound.hearsWakeWord()).toBe(true);
    expect(sound.wakeWordProblem()).toBeUndefined();
    // The next touches are nothing to it.
    await touch(how);
    expect(browser.openCount).toBe(1);
  }
});

test("a browser that does not play without a touch waits for one, with no microphone open", async () => {
  const { sound, browser, touch } = await setUpListening(true, false);
  expect(sound.wakeWordProblem()).toBeUndefined();
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS);
  expect(sound.wakeWordProblem()).toBe("needs_touch");
  expect(browser.openMicrophones).toBe(0);
  browser.isPlaying = true;
  await touch();
  expect(sound.hearsWakeWord()).toBe(true);
});

test("what is wrong with the microphone is told in place of the wait for a touch", async () => {
  const { sound, browser, touch } = await setUpListening(false);
  browser.failure = "refused";
  await touch();
  expect(sound.wakeWordProblem()).toBe("refused");
  // Only its button asks again.
  await touch();
  expect(browser.openCount).toBe(1);
  browser.failure = undefined;
  sound.tryAgain();
  await settle();
  expect(sound.hearsWakeWord()).toBe(true);

  // Nobody can be asked without a certificate, so that is told at once.
  const { sound: untrusted, browser: other, connect } = setUp();
  other.failure = "no_certificate";
  untrusted.setWakeWord(true, false);
  await connect();
  expect(untrusted.wakeWordProblem()).toBe("no_certificate");
});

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

test("a recording opens the microphone and lets go of it, and home hears nothing of it", async () => {
  const { sound, browser, sent, recorded, recordedByCore, startTake } = setUp();
  await startTake();
  expect(browser.openMicrophones).toBe(1);
  // Not even that there is a microphone now.
  expect(sent.splice(0)).toEqual(["join", "take 1 sentence"]);
  recordedByCore({ recordingNumber: 1, levelDbfs: -20 });
  await startTake("wake_word");
  expect(sent.splice(0)).toEqual(["take 1 wake_word"]);
  sound.endRecording();
  expect(sent.splice(0)).toEqual(["recording over", "leave"]);
  expect(browser.openMicrophones).toBe(0);

  // What is late from before belongs to no take of the next one.
  await startTake();
  expect(sent.splice(0)).toEqual(["join", "take 2 sentence"]);
  recordedByCore({ recordingNumber: 1, levelDbfs: -30 });
  expect(recorded).toEqual([{ recordingNumber: 1, levelDbfs: -20 }]);
});

test("in a call home is told that the person is muted before a take begins", async () => {
  const { sound, browser, allNews, startCall, startTake } = setUp();
  await startCall();
  allNews();
  await startTake();
  expect(allNews()).toEqual([
    "listen no more",
    "quiet",
    "call.mute true",
    "take 2 sentence",
  ]);
  // The call stays muted, whatever is touched there.
  sound.bridge.send("call.mute", { muted: false });
  expect(allNews()).toEqual(["call.mute true"]);
  sound.endRecording();
  expect(allNews()).toEqual(["recording over", "listen 3", "call.mute false"]);
  expect(browser.openCount).toBe(1);

  // The call ends during a recording, which goes on.
  await startTake();
  allNews();
  sound.bridge.send("call.end", {});
  expect(allNews()).toEqual(["call.end"]);
  expect(browser.isHeard).toBe(true);
});

test("a page out of view pauses the recording, which does not go on by itself", async () => {
  const { browser, allNews, recorded, startTake, show } = setUp();
  await startTake();
  allNews();
  await show("hidden");
  expect(recorded).toEqual(["paused"]);
  expect(browser.openMicrophones).toBe(0);
  await show("visible");
  expect(browser.openMicrophones).toBe(0);
  expect(allNews()).toEqual(["recording over", "leave"]);
  await startTake();
  expect(allNews()).toEqual(["join", "take 2 sentence"]);
});

test("a recording that cannot be heard says why, and can be tried again", async () => {
  for (const failure of [
    "refused",
    "no_microphone",
    "taken",
    "no_certificate",
  ] as const) {
    const { browser, recorded, startTake } = setUp();
    browser.failure = failure;
    await startTake();
    expect(recorded).toEqual([failure]);
    browser.failure = undefined;
    await startTake();
    expect(browser.isHeard).toBe(true);
    browser.lose();
    expect(recorded).toEqual([failure, "taken"]);
    expect(browser.openMicrophones).toBe(0);
  }
});

test("a call stays muted while the recording is paused, until it is over", async () => {
  const { sound, browser, allNews, startCall, startTake, show } = setUp();
  await startCall();
  await startTake();
  allNews();
  sound.pauseRecording();
  sound.bridge.send("call.mute", { muted: false });
  // Also after the page was out of view.
  await show("hidden");
  await show("visible");
  expect(browser.isHeard).toBe(false);
  expect(allNews()).toEqual(["recording over", "call.mute true"]);
  await startTake();
  expect(allNews()).toEqual(["take 3 sentence"]);
  sound.pauseRecording();
  sound.endRecording();
  expect(allNews()).toEqual(["recording over", "listen 4", "call.mute false"]);
});

test("a person who allows the microphone late goes on by themselves", async () => {
  const { sound, browser, recorded, startTake } = setUp();
  browser.isAsking = true;
  await startTake();
  await vi.advanceTimersByTimeAsync(ALLOWING_WAIT_MS);
  // The screens drop the take that failed.
  sound.pauseRecording();
  browser.allow();
  await settle();
  expect(recorded).toEqual(["refused", "allowed"]);
  await startTake();
  expect(browser.isHeard).toBe(true);
  expect(browser.openCount).toBe(1);
  sound.endRecording();

  // Who left the page meanwhile gets no open microphone.
  await startTake();
  await vi.advanceTimersByTimeAsync(ALLOWING_WAIT_MS);
  sound.endRecording();
  browser.allow();
  await settle();
  expect(recorded).toEqual(["refused", "allowed", "refused"]);
  expect(browser.openMicrophones).toBe(0);
});

test("a take that another app cut off leaves the call muted until the recording is over", async () => {
  const { sound, browser, recorded, news, startCall, startTake } = setUp();
  await startCall();
  await startTake();
  news();
  browser.lose();
  browser.bringBack();
  await settle();
  expect(recorded).toEqual(["taken"]);
  expect(browser.isHeard).toBe(false);
  expect(news()).toEqual(["recording over"]);
  sound.endRecording();
  expect(news()).toEqual(["call.mute false"]);
});

test("an answer that came while the page was out of view is told once it is seen", async () => {
  for (const isAnsweredHidden of [true, false]) {
    const { browser, recorded, startTake, show } = setUp();
    browser.isAsking = true;
    await startTake();
    await vi.advanceTimersByTimeAsync(ALLOWING_WAIT_MS);
    await show("hidden");
    const answer = () => {
      browser.allow();
      return settle();
    };
    if (isAnsweredHidden) await answer();
    expect(recorded).toEqual(["refused"]);
    await show("visible");
    if (!isAnsweredHidden) await answer();
    expect(recorded).toEqual(["refused", "allowed"]);
    expect(browser.openMicrophones).toBe(0);
  }
});

test("a page that goes out of view while it looks at the permission opens nothing", async () => {
  const { sound, browser, connect, show } = setUp();
  browser.isAllowed = true;
  sound.setWakeWord(true, false);
  const connected = connect();
  // The browser has not answered yet.
  const hidden = show("hidden");
  await Promise.all([connected, hidden]);
  expect(browser.openCount).toBe(0);
  await show("visible");
  expect(sound.hearsWakeWord()).toBe(true);
});

test("on an iPhone a paused recording keeps the microphone, and nobody hears it", async () => {
  const { sound, browser, connect, startTake } = setUp({
    keepsMicrophone: true,
  });
  sound.setWakeWord(true, false);
  await connect();
  await startTake();
  sound.pauseRecording();
  expect(browser.openMicrophones).toBe(1);
  expect(browser.isHeard).toBe(false);
  sound.endRecording();
  await settle();
  expect(sound.hearsWakeWord()).toBe(true);
  expect(browser.openCount).toBe(1);
});

test("the wake word waits until a recording that is paused is over", async () => {
  const { sound, browser, allNews, startTake, show } =
    await setUpListening(true);
  await startTake();
  allNews();
  sound.pauseRecording();
  expect(allNews()).toEqual(["recording over"]);
  expect(browser.openMicrophones).toBe(0);
  sound.endRecording();
  await settle();
  expect(sound.hearsWakeWord()).toBe(true);

  await startTake();
  sound.pauseRecording();
  await show("hidden");
  await show("visible");
  expect(sound.hearsWakeWord()).toBe(false);
  expect(browser.openMicrophones).toBe(0);
  sound.endRecording();
  await settle();
  expect(sound.hearsWakeWord()).toBe(true);
});

test("a recording waits for the browser to play, also while it asks the person", async () => {
  const { browser, recorded, startTake } = setUp();
  browser.isPlaying = false;
  browser.isAsking = true;
  await startTake();
  await vi.advanceTimersByTimeAsync(2 * PLAYING_WAIT_MS);
  expect(recorded).toEqual([]);
  browser.play(true);
  await vi.advanceTimersByTimeAsync(ALLOWING_WAIT_MS);
  expect(recorded).toEqual(["refused"]);

  browser.isAsking = false;
  browser.isPlaying = false;
  await startTake();
  await vi.advanceTimersByTimeAsync(PLAYING_WAIT_MS);
  expect(recorded).toEqual(["refused", "no_sound"]);
  expect(browser.openMicrophones).toBe(0);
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
