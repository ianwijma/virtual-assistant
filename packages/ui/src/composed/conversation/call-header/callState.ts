export type CallState =
  // The conversation is open, and the microphone waits for the key or the wake word.
  | "ready"
  | "listening"
  | "speaking"
  | "thinking"
  | "asking"
  | "closing"
  | "muted"
  // The microphone should be open and gives no sound: nothing is heard.
  | "no_microphone"
  // The assistant speaks and there is no speaker: nobody hears it.
  | "no_speaker";

export type CallStateLine = {
  /** The word after the dot. */
  word: string;
  /** The length of the call. Only Listening carries it. */
  time?: string;
  /** The accent, neutral for Closing, and danger when nothing is heard. */
  dot: "accent" | "neutral" | "danger";
};

const nothingHeard: ReadonlySet<CallState> = new Set([
  "muted",
  "no_microphone",
  "no_speaker",
]);

const words: Record<CallState, string> = {
  ready: "Ready",
  listening: "Listening",
  speaking: "Speaking",
  thinking: "Thinking",
  asking: "Asking",
  closing: "Closing…",
  muted: "Muted",
  no_microphone: "No microphone",
  no_speaker: "No speaker",
};

/** What the state line of a call says: the word, the time (Listening only) and the dot. */
export function callStateLine(state: CallState, time?: string): CallStateLine {
  return {
    word: words[state],
    time: state === "listening" ? time : undefined,
    dot: nothingHeard.has(state)
      ? "danger"
      : state === "closing"
        ? "neutral"
        : "accent",
  };
}
