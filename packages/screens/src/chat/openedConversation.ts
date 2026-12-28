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
};

/**
 * The thread of an opened conversation: what home kept of it, and then what came
 * in since. Lines that are in both show as they came in, with their cards.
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
  const liveLines = live.lines.filter(isOfIt);
  const firstLive = liveLines[0]?.line ?? Number.POSITIVE_INFINITY;
  const earlier = keptLines
    .filter((kept) => kept.line < firstLive)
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
  return {
    assistantId,
    lines: [...earlier, ...liveLines],
    // A card stands after the line that was the last one when it came.
    cards: live.cards
      .filter((card) => isOfIt(live.lines[card.linesBefore - 1]))
      .map((card) => ({
        ...card,
        linesBefore:
          earlier.length +
          live.lines.slice(0, card.linesBefore).filter(isOfIt).length,
      })),
  };
}
