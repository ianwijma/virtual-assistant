import type { VoiceText } from "@heem/bridge";
import type { ConversationEntry } from "@heem/ui";

/** One line of the thread as it grows from `voice.text` messages. */
export type ConversationLine = {
  /** Counts the conversations: line numbers start at 1 again in each. */
  conversation: number;
  line: number;
  side: "assistant" | "me";
  text: string;
  done: boolean;
};

/** The lines kept, with the assistant whose conversation they are. */
export type AssistantLines = {
  assistantId: string;
  lines: ConversationLine[];
};

/** The lines of this assistant's conversation: empty after a switch. */
export function linesOf(
  kept: AssistantLines,
  assistantId: string,
): ConversationLine[] {
  return kept.assistantId === assistantId ? kept.lines : [];
}

/**
 * Adds the words to the line of that number in that conversation, or starts
 * a new line.
 */
export function applyVoiceText(
  lines: ConversationLine[],
  message: VoiceText,
  conversation = 0,
): ConversationLine[] {
  const same = (entry: ConversationLine) =>
    entry.conversation === conversation && entry.line === message.line;
  const known = lines.some(same);
  if (known) {
    return lines.map((entry) =>
      same(entry)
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
      line: message.line,
      side: message.from === "assistant" ? "assistant" : "me",
      text: message.append,
      done: message.done,
    },
  ];
}

/** One message entry per line, in order. */
export function conversationEntries(
  lines: ConversationLine[],
): ConversationEntry[] {
  return lines.map((entry) => ({
    kind: "message",
    id: `line-${entry.conversation}-${entry.line}`,
    side: entry.side,
    text: entry.text,
  }));
}
