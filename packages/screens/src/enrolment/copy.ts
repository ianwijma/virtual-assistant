// The words of the enrolment pages that depend on the wake words, or on what
// went wrong.
import type { RecorderFailure } from "./recorder";
import type { EnrolmentApp, EnrolmentScreen, WakeWordName } from "./screen";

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

/** What a browser says while it does not trust the certificate of home. */
export const certificateWords = {
  title: "This device needs a certificate",
  text: "The browser gives Heem no microphone without the certificate of your home.",
  button: "Show how",
};

/** What the page says when the microphone cannot record. */
export function failureWords(
  reason: RecorderFailure,
  app: EnrolmentApp,
): { title: string; text: string } {
  switch (reason) {
    case "no_certificate":
      return certificateWords;
    case "microphone_in_use":
      return {
        title: "The microphone is not available",
        text: "Another app may be using it. Close that app, then try again.",
      };
    case "microphone_not_allowed":
      return {
        title: "Allow the microphone",
        text: {
          phone:
            "Heem is not allowed to use the microphone. Allow it in your phone’s settings, then come back.",
          desktop:
            "Heem is not allowed to use the microphone. Unlock the computer, or allow it in its settings, then try again.",
          browser: "Allow it for this page in the browser, then try again.",
        }[app],
      };
    case "microphone_not_found":
      return {
        title: "Connect a microphone",
        text:
          app === "desktop"
            ? "Plug one in, or choose another below."
            : "Plug one in, then try again.",
      };
  }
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
