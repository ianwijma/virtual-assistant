import type { VoiceText } from "@heem/bridge";
import { expect, test } from "vitest";
import {
  applyToolsUsed,
  applyVoiceText,
  type ConversationLine,
  conversationEntries,
  conversationOf,
} from "./conversationLines";

test("another assistant starts with an empty conversation", () => {
  const lines = applyVoiceText([], message({ append: "Hello" }));
  const kept = [{ assistantId: "juno", lines, cards: [] }];
  expect(conversationOf(kept, "juno").lines).toEqual(lines);
  expect(conversationOf(kept, "mira").lines).toEqual([]);
});

function message(overrides: Partial<VoiceText>): VoiceText {
  return { line: 1, from: "assistant", append: "", done: false, ...overrides };
}

test("the advanced line stands under the newest answer, and goes when it is off", () => {
  const spoken = [
    message({ append: "Hello.", done: true }),
    message({ line: 2, append: "Done.", done: true }),
    message({ line: 3, from: "typed", append: "Thanks", done: true }),
  ].reduce(
    (kept, next) => applyVoiceText(kept, next),
    [] as ConversationLine[],
  );
  const lines = applyToolsUsed(spoken, {
    screen_composed: true,
    tool_names: ["timers.set_timer", "lists.add_item"],
  });
  const shown = (advanced: boolean) =>
    conversationEntries(lines, [], undefined, { advanced }).map((entry) =>
      entry.kind === "message" ? entry.advanced : undefined,
    );
  expect(shown(true)).toEqual([
    undefined,
    "Screen composed. Tools: timers.set_timer, lists.add_item",
    undefined,
  ]);
  expect(shown(false)).toEqual([undefined, undefined, undefined]);
});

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

test("a spoken turn that reuses the numbers of a typed one gets its own lines", () => {
  const lines = [
    message({ from: "typed", append: "Show a card", done: true }),
    message({ line: 2, append: "Here it is.", done: true }),
    message({ line: 4, append: "You entered Ada.", done: true }),
    message({ from: "heard", append: "Open the settings.", done: true }),
    message({ line: 2, append: "They are" }),
    message({ line: 2, append: " open" }),
    // Cut off: this answer is never marked complete.
    message({ from: "heard", append: "Thanks.", done: true }),
    message({ line: 2, append: "Any time." }),
    message({ line: 2, done: true }),
  ].reduce(
    (kept, next) => applyVoiceText(kept, next),
    [] as ConversationLine[],
  );
  expect(lines.map((entry) => [entry.side, entry.text])).toEqual([
    ["me", "Show a card"],
    ["assistant", "Here it is."],
    ["assistant", "You entered Ada."],
    ["me", "Open the settings."],
    ["assistant", "They are open"],
    ["me", "Thanks."],
    ["assistant", "Any time."],
  ]);
  const ids = conversationEntries(lines).map((entry) => entry.id);
  expect(new Set(ids).size).toBe(ids.length);
});

test("a new line number adds a line after the others", () => {
  const lines = applyVoiceText(
    applyVoiceText([], message({ line: 1, append: "One" })),
    message({ line: 2, append: "Two" }),
  );
  expect(lines.map((entry) => entry.line)).toEqual([1, 2]);
  expect(conversationEntries(lines).map((entry) => entry.id)).toEqual([
    "line-0",
    "line-1",
  ]);
});

test("heard and typed are the person, assistant is the assistant", () => {
  const sides = (["heard", "typed", "assistant"] as const).map(
    (from, index) =>
      applyVoiceText([], message({ line: index, from, append: "x" }))[0]?.side,
  );
  expect(sides).toEqual(["me", "me", "assistant"]);
});
