import type { Bridge } from "@heem/bridge";
import { expect, test, vi } from "vitest";
import {
  accentNameOf,
  type SpeakerChipState,
  watchSpeakerChip,
} from "./useSpeakerChip";

test("the accent is the accent_name of the setting's object", () => {
  expect(accentNameOf({ accent_name: "ember" })).toBe("ember");
  expect(accentNameOf("moss")).toBe("moss");
  expect(accentNameOf({ accent_name: "nope" })).toBeUndefined();
  expect(accentNameOf(undefined)).toBeUndefined();
});

/** A bridge that pushes what the test says and records what is sent. */
function fakeBridge() {
  const listeners = new Map<string, Set<(body: unknown) => void>>();
  const send = vi.fn();
  const bridge = {
    send,
    on: (type: string, listener: (body: unknown) => void) => {
      const set = listeners.get(type) ?? new Set();
      set.add(listener);
      listeners.set(type, set);
      return () => set.delete(listener);
    },
  } as unknown as Bridge;
  const push = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  return { bridge, send, push };
}

function watch() {
  const { bridge, send, push } = fakeBridge();
  const shown: (SpeakerChipState | undefined)[] = [];
  const watcher = watchSpeakerChip(
    bridge,
    (chip) => shown.push(chip),
    async () => undefined,
  );
  return { send, push, shown, watcher };
}

test("a touch on a recognised chip reports it and keeps the chip until the server sends guest", () => {
  const { send, push, shown, watcher } = watch();
  push("speaker.recognised", {
    chip: 1,
    person: "p1",
    name: "Alex",
    has_photo: false,
  });
  expect(shown.at(-1)).toMatchObject({
    kind: "person",
    chip: 1,
    name: "Alex",
  });
  watcher.reportWrongMatch();
  expect(send).toHaveBeenCalledWith("speaker.wrong_match", { chip: 1 });
  expect(shown.at(-1)).toMatchObject({ kind: "person", chip: 1 });
  push("speaker.guest", {});
  expect(shown.at(-1)).toEqual({ kind: "guest" });
});

test("a guest voice shows the Guest chip, which reports nothing", () => {
  const { send, push, shown, watcher } = watch();
  push("speaker.guest", {});
  expect(shown.at(-1)).toEqual({ kind: "guest" });
  watcher.reportWrongMatch();
  expect(send).not.toHaveBeenCalled();
});

test("the chip is cleared on the fallback, and stays through a refusal", () => {
  const { push, shown, watcher } = watch();
  push("speaker.guest", {});
  // A refused later voice sends nothing the chip follows.
  push("voice.state", { state: "thinking" });
  expect(shown.at(-1)).toEqual({ kind: "guest" });
  watcher.clear();
  expect(shown.at(-1)).toBeUndefined();
});

test("the chip is cleared when the conversation closes", () => {
  const { push, shown } = watch();
  push("speaker.guest", {});
  push("voice.closed", {});
  expect(shown.at(-1)).toBeUndefined();
});
