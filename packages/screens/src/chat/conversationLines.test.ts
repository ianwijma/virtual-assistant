import type { VoiceText } from "@heem/bridge";
import { expect, test } from "vitest";
import {
  applyVoiceText,
  conversationEntries,
  conversationOf,
} from "./conversationLines";

test("another assistant starts with an empty conversation", () => {
  const lines = applyVoiceText([], message({ append: "Hello" }));
  const kept = { assistantId: "juno", lines, cards: [] };
  expect(conversationOf(kept, "juno").lines).toEqual(lines);
  expect(conversationOf(kept, "mira").lines).toEqual([]);
});

function message(overrides: Partial<VoiceText>): VoiceText {
  return { line: 1, from: "assistant", append: "", done: false, ...overrides };
}

test("words for a known line are appended to it", () => {
  const first = applyVoiceText([], message({ append: "Hello" }));
  const second = applyVoiceText(
    first,
    message({ append: " there", done: true }),
  );
  expect(second).toEqual([
    {
      conversation: 0,
      line: 1,
      side: "assistant",
      text: "Hello there",
      done: true,
    },
  ]);
});

test("line 1 of a new conversation does not merge into the old line 1", () => {
  const old = applyVoiceText([], message({ append: "Old" }), 0);
  const lines = applyVoiceText(old, message({ append: "New" }), 1);
  expect(lines.map((entry) => entry.text)).toEqual(["Old", "New"]);
  expect(
    new Set(conversationEntries(lines).map((entry) => entry.id)).size,
  ).toBe(2);
});

test("a new line number adds a line after the others", () => {
  const lines = applyVoiceText(
    applyVoiceText([], message({ line: 1, append: "One" })),
    message({ line: 2, append: "Two" }),
  );
  expect(lines.map((entry) => entry.line)).toEqual([1, 2]);
  expect(conversationEntries(lines).map((entry) => entry.id)).toEqual([
    "line-0-1",
    "line-0-2",
  ]);
});

test("heard and typed are the person, assistant is the assistant", () => {
  const sides = (["heard", "typed", "assistant"] as const).map(
    (from, index) =>
      applyVoiceText([], message({ line: index, from, append: "x" }))[0]?.side,
  );
  expect(sides).toEqual(["me", "me", "assistant"]);
});
