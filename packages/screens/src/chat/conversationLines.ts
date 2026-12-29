import type { PanelPageOffered, ToolsUsed, VoiceText } from "@heem/bridge";
import type { ConversationEntry } from "@heem/ui";
import type { ReactNode } from "react";
import type { ConversationCard } from "./conversationCards";

/** One line of the thread as it grows from `voice.text` messages. */
export type ConversationLine = {
  /** Counts the conversations: line numbers start at 1 again in each. */
  conversation: number;
  /** The conversation it is of, when the words that started it chose one. */
  conversationId?: string;
  line: number;
  side: "assistant" | "me";
  text: string;
  done: boolean;
  /** What the answer was made with, when the server told it. */
  toolsUsed?: ToolsUsed;
  /** The page of the admin panel the answer is about: a button under it. */
  offeredPage?: PanelPageOffered;
};

/** The lines and cards kept, with the assistant whose conversation they are. */
export type AssistantConversation = {
  assistantId: string;
  lines: ConversationLine[];
  cards: ConversationCard[];
};

/** This assistant's conversation: empty when none is kept. */
export function conversationOf(
  kept: AssistantConversation[],
  assistantId: string,
): AssistantConversation {
  return (
    kept.find((one) => one.assistantId === assistantId) ?? {
      assistantId,
      lines: [],
      cards: [],
    }
  );
}

/**
 * Adds the words to the line of that number in that conversation while it is
 * still being written, or starts a new line. A number can come again: spoken
 * and typed turns are counted apart. A complete line gets no more words, and
 * neither does an answer the person has spoken or typed after.
 */
export function applyVoiceText(
  lines: ConversationLine[],
  message: VoiceText,
  conversation = 0,
  conversationId?: string,
): ConversationLine[] {
  const side = message.from === "assistant" ? "assistant" : "me";
  const lastOfPerson = lines.map((entry) => entry.side).lastIndexOf("me");
  const open = lines.find(
    (entry, index) =>
      index >= lastOfPerson &&
      !entry.done &&
      entry.side === side &&
      entry.conversation === conversation &&
      entry.line === message.line,
  );
  if (open) {
    return lines.map((entry) =>
      entry === open
        ? {
            ...entry,
            text: entry.text + message.append,
            done: message.done,
          }
        : entry,
    );
  }
  return [
    ...lines,
    {
      conversation,
      ...(conversationId === undefined ? {} : { conversationId }),
      line: message.line,
      side,
      text: message.append,
      done: message.done,
    },
  ];
}

/** Keeps something on the line of an answer: the assistant's newest. */
function onNewestAnswer(
  lines: ConversationLine[],
  added: Pick<ConversationLine, "toolsUsed" | "offeredPage">,
): ConversationLine[] {
  const newest = lines.map((entry) => entry.side).lastIndexOf("assistant");
  return lines.map((entry, index) =>
    index === newest ? { ...entry, ...added } : entry,
  );
}

/** Keeps what the newest answer was made with. */
export function applyToolsUsed(
  lines: ConversationLine[],
  toolsUsed: ToolsUsed,
): ConversationLine[] {
  return onNewestAnswer(lines, { toolsUsed });
}

/** Keeps the page that the newest answer is about. */
export function applyOfferedPage(
  lines: ConversationLine[],
  offeredPage: PanelPageOffered,
): ConversationLine[] {
  return onNewestAnswer(lines, { offeredPage });
}

/** The advanced line, such as "Screen composed. Tools: timers.set_timer". */
export function advancedLine(toolsUsed: ToolsUsed): string {
  const names = toolsUsed.tool_names;
  return [
    toolsUsed.screen_composed ? "Screen composed" : "",
    names.length > 0 ? `Tools: ${names.join(", ")}` : "",
  ]
    .filter(Boolean)
    .join(". ");
}

/**
 * One message entry per line, in order, and each card after the lines that
 * were there when it came. `advanced`: with the advanced line under an answer.
 * `largeCardIds`: the cards that show large, as wide as the thread.
 * `drawOfferedPage`: the button under an answer. Without it there is none.
 */
export function conversationEntries(
  lines: ConversationLine[],
  cards: ConversationCard[] = [],
  drawCard: (card: ConversationCard) => ReactNode = () => null,
  {
    advanced = true,
    largeCardIds = [],
    drawOfferedPage,
  }: {
    advanced?: boolean;
    largeCardIds?: readonly string[];
    drawOfferedPage?: (page: PanelPageOffered) => ReactNode;
  } = {},
): ConversationEntry[] {
  const cardsAfter = (count: number) =>
    cards
      .filter((card) => card.linesBefore === count)
      .map(
        (card): ConversationEntry => ({
          kind: "card",
          id: `card-${card.composed.card_id}`,
          card: drawCard(card),
          large: largeCardIds.includes(card.composed.card_id),
        }),
      );
  return [
    ...cardsAfter(0),
    ...lines.flatMap((entry, index): ConversationEntry[] => [
      {
        kind: "message",
        // Its place: lines are only added at the end, and a number can repeat.
        id: `line-${index}`,
        side: entry.side,
        text: entry.text,
        advanced:
          advanced && entry.toolsUsed
            ? advancedLine(entry.toolsUsed)
            : undefined,
      },
      ...(entry.offeredPage && drawOfferedPage
        ? [
            {
              kind: "card" as const,
              id: `page-${index}`,
              card: drawOfferedPage(entry.offeredPage),
            },
          ]
        : []),
      ...cardsAfter(index + 1),
    ]),
  ];
}
