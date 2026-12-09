import type { VoiceText } from "@heem/bridge";
import type { ConversationEntry } from "@heem/ui";

/** One line of the thread as it grows from `voice.text` messages. */
export type ConversationLine = {
  line: number;
  side: "assistant" | "me";
  text: string;
  done: boolean;
};

/** Adds the words to the line of that number, or starts a new line. */
export function applyVoiceText(
  lines: ConversationLine[],
  message: VoiceText,
): ConversationLine[] {
  const known = lines.some((entry) => entry.line === message.line);
  if (known) {
    return lines.map((entry) =>
      entry.line === message.line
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
    id: `line-${entry.line}`,
    side: entry.side,
    text: entry.text,
  }));
}
