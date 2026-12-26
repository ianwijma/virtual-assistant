import { expect, test } from "vitest";
import type { ConversationLine } from "../chat/conversationLines";
import { captionLimit, captionWords } from "./captionWords";

const line = (
  side: ConversationLine["side"],
  text: string,
  conversation = 1,
): ConversationLine => ({ conversation, line: 1, side, text, done: true });

test("the sentence of the moment, after the one before it", () => {
  expect(
    captionWords([line("assistant", "Sure. The pasta is on. Nine left")], 1),
  ).toEqual({ said: "The pasta is on.", now: "Nine left" });
  expect(captionWords([line("assistant", "Sure.")], 1)).toEqual({
    now: "Sure.",
  });
});

test("a long sentence shows its end, cut at a word", () => {
  const caption = captionWords([line("assistant", "word ".repeat(80))], 1);
  expect(caption?.said).toBeUndefined();
  expect(caption?.now.startsWith("…word")).toBe(true);
  expect(caption?.now.length).toBeLessThanOrEqual(captionLimit + 1);
});

test("nothing after the person spoke, or from an earlier conversation", () => {
  expect(
    captionWords([line("assistant", "Done."), line("me", "Thanks")], 1),
  ).toBeUndefined();
  expect(captionWords([line("assistant", "Done.", 0)], 1)).toBeUndefined();
  expect(captionWords([], 1)).toBeUndefined();
});
