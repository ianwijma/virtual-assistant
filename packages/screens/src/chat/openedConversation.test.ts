import type { ComposedCard } from "@heem/bridge";
import { expect, test } from "vitest";
import type { ConversationLine } from "./conversationLines";
import { openedThread } from "./openedConversation";

const live = (
  conversationId: string | undefined,
  line: number,
  text: string,
): ConversationLine => ({
  conversation: 0,
  conversationId,
  line,
  side: "me",
  text,
  done: true,
});
const kept = (line: number, line_text: string) => ({
  line,
  from: "typed" as const,
  line_text,
  said_at: 0,
});
const card = (card_id: string, linesBefore: number) => ({
  composed: { card_id } as ComposedCard,
  linesBefore,
  state: "open" as const,
});

test("kept lines come first, then what came in, with only its own cards", () => {
  const thread = openedThread(
    {
      assistantId: "juno",
      conversationId: "c1",
      canGoOn: true,
      keptLines: [kept(1, "Old"), kept(2, "Older words of a live line")],
    },
    {
      assistantId: "juno",
      lines: [
        live(undefined, 1, "Said aloud"),
        live("c1", 2, "Live"),
        live("c1", 3, "Next"),
      ],
      cards: [card("other", 1), card("own", 2)],
    },
  );
  expect(thread.lines.map((line) => line.text)).toEqual([
    "Old",
    "Live",
    "Next",
  ]);
  expect(
    thread.cards.map((one) => [one.composed.card_id, one.linesBefore]),
  ).toEqual([["own", 2]]);
});

test("lines that were said elsewhere stand between and after those that came in here", () => {
  const thread = openedThread(
    {
      assistantId: "juno",
      conversationId: "c1",
      canGoOn: true,
      keptLines: [1, 2, 3, 4, 5].map((line) => kept(line, `Kept ${line}`)),
    },
    {
      assistantId: "juno",
      lines: [live("c1", 1, "Live 1"), live("c1", 4, "Live 4")],
      cards: [card("first", 1), card("later", 2)],
    },
  );
  expect(thread.lines.map((line) => line.text)).toEqual([
    "Live 1",
    "Kept 2",
    "Kept 3",
    "Live 4",
    "Kept 5",
  ]);
  expect(thread.cards.map((one) => one.linesBefore)).toEqual([1, 4]);
});

test("a new conversation is empty until its first words went out", () => {
  const thread = openedThread(
    { assistantId: "juno", canGoOn: true, keptLines: [] },
    { assistantId: "juno", lines: [live("c1", 1, "Before")], cards: [] },
  );
  expect(thread.lines).toEqual([]);
});
