import type { CallCaptions } from "@heem/ui";
import type { ConversationLine } from "../chat/conversationLines";

/** The most characters the line shows: about four rows of 320 wide. */
export const captionLimit = 140;

/** The end of `text` in at most `limit` characters, cut at a word. */
function endOf(text: string, limit: number): string {
  const characters = [...text];
  if (characters.length <= limit) return text;
  const cut = characters.slice(-limit).join("");
  const space = cut.search(/\s/);
  return `…${(space < 0 ? cut : cut.slice(space)).trimStart()}`;
}

/**
 * The captions of a call: the sentence the assistant's newest words are in,
 * after the sentence before it when both fit. None when the person spoke
 * last, or when the last words are of an earlier conversation.
 */
export function captionWords(
  lines: readonly ConversationLine[],
  conversation: number,
): CallCaptions | undefined {
  const newest = lines.at(-1);
  if (newest?.side !== "assistant" || newest.conversation !== conversation)
    return undefined;
  const words = newest.text.replace(/\s+/g, " ").trim();
  if (!words) return undefined;
  const sentences = words.split(/(?<=[.!?…。！？؟])\s+/u);
  const now = endOf(sentences.at(-1) ?? "", captionLimit);
  const said = sentences.at(-2);
  const bothFit = said !== undefined && [...said, ...now].length < captionLimit;
  return bothFit ? { said, now } : { now };
}
