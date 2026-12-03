import type { Bridge, VoiceText } from "@heem/bridge";

export type ConversationLine = {
  line: number;
  from: VoiceText["from"];
  text: string;
  done: boolean;
};

/** Add the new text to the line with the same number, or start that line. */
export function applyVoiceText(
  lines: ConversationLine[],
  body: VoiceText,
): ConversationLine[] {
  const done = body.done;
  const found = lines.some((line) => line.line === body.line);
  if (!found) {
    return [
      ...lines,
      { line: body.line, from: body.from, text: body.append, done },
    ];
  }
  return lines.map((line) =>
    line.line === body.line
      ? { ...line, text: line.text + body.append, done }
      : line,
  );
}

// The one assistant of the reference conversation. The choice of assistant
// comes later.
const ASSISTANT = "assistant-1";

/** Send what the person typed to the assistant. */
export function sendTyped(bridge: Bridge, text: string) {
  return bridge.send("voice.typed", { assistant: ASSISTANT, text });
}
