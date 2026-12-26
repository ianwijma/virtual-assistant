// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import { captionWords } from "./captionWords";
import { useCallCaptions } from "./useCallCaptions";

const clause = (clause_text: string, clause_start_sample = 0) => ({
  clause_text,
  clause_start_sample,
});

function captions() {
  const listeners = new Map<string, (body: unknown) => void>();
  const bridge = {
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, listener);
      return () => listeners.delete(type);
    },
  } as unknown as Bridge;
  const { result } = renderHook(() => useCallCaptions(bridge));
  const bring = (type: string, body: unknown = {}) =>
    act(() => listeners.get(type)?.(body));
  const played = (samples_played: number, playback_stopped = false) =>
    bring("voice.played", { samples_played, playback_stopped });
  bring("voice.speech_clause", clause("The pasta is on,"));
  bring("voice.speech_clause", clause("nine minutes left.", 1000));
  bring("voice.speech_clause", clause("Anything else?", 2000));
  bring("voice.state", { state: "speaking" });
  return { now: () => result.current, bring, played };
}

test("the line follows what is heard, not what has arrived", () => {
  const { now, played } = captions();
  expect(now()).toBeUndefined();
  played(100);
  expect(now()).toEqual({ now: "The pasta is on," });
  played(1500);
  expect(now()).toEqual({
    said: "The pasta is on,",
    now: "nine minutes left.",
  });
  // A new sentence starts on its own.
  played(2100);
  expect(now()).toEqual({ now: "Anything else?" });
});

test("an answer that is paused goes on where it was", () => {
  const { now, bring, played } = captions();
  played(1500);
  bring("voice.state", { state: "listening" });
  expect(now()).toBeUndefined();
  // A late report of the sound before the pause.
  played(1600);
  expect(now()).toBeUndefined();
  bring("voice.state", { state: "speaking" });
  played(1700);
  expect(now()?.now).toBe("nine minutes left.");
});

test.each([
  [
    "the sound stops",
    "voice.played",
    { samples_played: 9, playback_stopped: true },
  ],
  ["the assistant listens again", "voice.state", { state: "listening" }],
  ["the call ends", "voice.closed", {}],
  ["the connection breaks", "session.connect_failed", {}],
])("the line goes away when %s", (_, type, body) => {
  const { now, bring, played } = captions();
  played(100);
  expect(now()).toBeDefined();
  bring(type, body);
  expect(now()).toBeUndefined();
});

test("a notification that is read out brings no caption of the answer before back", () => {
  const { now, bring, played } = captions();
  played(1500);
  bring("voice.state", { state: "listening" });
  bring("voice.speech_clause", clause(""));
  bring("voice.state", { state: "speaking" });
  played(1500);
  expect(now()).toBeUndefined();
});

test("nothing is kept once nobody talks, and nothing shows before the sound", () => {
  const { now, bring, played } = captions();
  played(0);
  expect(now()).toBeUndefined();
  played(1500);
  expect(now()).toBeDefined();
  bring("voice.state", { state: "idle" });
  bring("voice.state", { state: "speaking" });
  played(1500);
  expect(now()).toBeUndefined();
});

test("a new answer takes nothing of the one before", () => {
  const { now, bring, played } = captions();
  played(2100);
  bring("voice.speech_clause", clause("Yes."));
  expect(now()).toBeUndefined();
  played(2100);
  expect(now()).toEqual({ now: "Yes." });
});

test("the clauses before are left out when they do not fit", () => {
  const long = `${"word ".repeat(27)}word,`;
  expect(captionWords([clause(long), clause("and more.")], 1)).toEqual({
    now: "and more.",
  });
});
