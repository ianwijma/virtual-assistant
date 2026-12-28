// The words of the enrolment pages that depend on the wake words.
import type { EnrolmentScreen, WakeWordName } from "./screen";

/** "About 40 seconds", and 15 more for each further wake word (decision 1944). */
export function aboutSeconds(wakeWordCount: number): number {
  return 40 + 15 * Math.max(0, wakeWordCount - 1);
}

/** The seconds for new wake words alone: 15 for each. */
export function aboutSecondsNewWakeWords(wakeWordCount: number): number {
  return 15 * Math.max(1, wakeWordCount);
}

function quoted(phrases: string[]): string {
  const marked = phrases.map((phrase) => `“${phrase}”`);
  const last = marked.pop();
  if (last === undefined) return "";
  return marked.length === 0 ? last : `${marked.join(", ")} and ${last}`;
}

/** "say “Hey Juno” five times" or "say “Hey Juno” and “Hey Bo” five times each". */
export function sayWakeWords(wakeWords: WakeWordName[]): string {
  const phrases = wakeWords.map((wakeWord) => wakeWord.phrase);
  return `say ${quoted(phrases)} five times${phrases.length > 1 ? " each" : ""}`;
}

/** "Read five sentences, then say “Hey Juno” five times." */
export function readAndSay(wakeWords: WakeWordName[]): string {
  return `Read five sentences, then ${sayWakeWords(wakeWords)}.`;
}

/** "Say “Okay Juno” five times." for the new wake words alone. */
export function sayNewWakeWords(wakeWords: WakeWordName[]): string {
  const said = sayWakeWords(wakeWords);
  return `${said.charAt(0).toUpperCase()}${said.slice(1)}.`;
}

/** The first assistant's name: the title of a page names the first wake word's assistant. */
export function firstAssistantName(wakeWords: WakeWordName[]): string {
  return wakeWords[0]?.assistantName ?? "";
}

/** "Since 12 March". */
export function sinceWords(since: number): string {
  const day = new Date(since).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
  });
  return `Since ${day}`;
}

/** The one sentence under the page title; the app's page head shows it. None on the other screens. */
export function enrolmentSentence(screen: {
  kind: EnrolmentScreen["kind"];
}): string | undefined {
  if (screen.kind === "start")
    return "Record your voice, so that your assistants know you on shared devices. On your own phone and tablet the wake word then works for you alone, and your own computer listens on after an answer.";
  if (screen.kind === "recorded")
    return "Your assistants know you on shared devices. On your own phone and tablet the wake word works for you alone, and your own computer listens on after an answer.";
  return undefined;
}
