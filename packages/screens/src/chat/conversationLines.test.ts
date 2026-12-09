import type { VoiceText } from "@heem/bridge";
import { expect, test } from "vitest";
import { applyVoiceText, conversationEntries } from "./conversationLines";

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
    { line: 1, side: "assistant", text: "Hello there", done: true },
  ]);
});

test("a new line number adds a line after the others", () => {
  const lines = applyVoiceText(
    applyVoiceText([], message({ line: 1, append: "One" })),
    message({ line: 2, append: "Two" }),
  );
  expect(lines.map((entry) => entry.line)).toEqual([1, 2]);
  expect(conversationEntries(lines).map((entry) => entry.id)).toEqual([
    "line-1",
    "line-2",
  ]);
});

test("heard and typed are the person, assistant is the assistant", () => {
  const sides = (["heard", "typed", "assistant"] as const).map(
    (from, index) =>
      applyVoiceText([], message({ line: index, from, append: "x" }))[0]?.side,
  );
  expect(sides).toEqual(["me", "me", "assistant"]);
});
