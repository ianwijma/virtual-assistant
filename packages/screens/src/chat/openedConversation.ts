import type { ConversationLine as KeptLine } from "@heem/bridge";
import type {
  AssistantConversation,
  ConversationLine,
} from "./conversationLines";

/** The conversation a person opened from the list, or a new one they start. */
export type OpenedConversation = {
  assistantId: string;
  /** Absent for a new one that has no words yet. */
  conversationId?: string;
  /** False: it can only be read. */
  canGoOn: boolean;
  /** Its lines as home keeps them, read when it was opened. */
  keptLines: KeptLine[];
  /** Its lines could not be read now, or home does not have it any more. */
  problem?: "not_read" | "gone";
};

/**
 * The thread of an opened conversation: what home kept of it and what came in
 * here, by the number of the line. It may have gone on elsewhere in between. A
 * line that is in both shows as it came in, with its cards.
 */
export function openedThread(
  opened: OpenedConversation,
  live: AssistantConversation,
): AssistantConversation {
  const { assistantId, conversationId, keptLines } = opened;
  if (conversationId === undefined)
    return { assistantId, lines: [], cards: [] };
  const isOfIt = (line?: ConversationLine) =>
    line?.conversationId === conversationId;
  const cameIn = new Set(
    live.lines.filter(isOfIt).map((liveLine) => liveLine.line),
  );
  const left = keptLines
    .filter((kept) => !cameIn.has(kept.line))
    .map(
      (kept): ConversationLine => ({
        conversation: -1,
        conversationId,
        line: kept.line,
        side: kept.from === "assistant" ? "assistant" : "me",
        text: kept.line_text,
        done: true,
      }),
    );
  const lines: ConversationLine[] = [];
  // How many lines stand here up to each line that came in: a card stands after
  // the line that was the last one when it came.
  const upTo = live.lines.map((liveLine) => {
    if (isOfIt(liveLine)) {
      while (left[0] && left[0].line < liveLine.line)
        lines.push(...left.splice(0, 1));
      lines.push(liveLine);
    }
    return lines.length;
  });
  return {
    assistantId,
    lines: [...lines, ...left],
    cards: live.cards
      .filter((card) => isOfIt(live.lines[card.linesBefore - 1]))
      .map((card) => ({
        ...card,
        linesBefore: upTo[card.linesBefore - 1] ?? 0,
      })),
  };
}
