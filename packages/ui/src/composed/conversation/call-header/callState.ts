export type CallState =
  // The conversation is open, and the microphone waits for the key or the wake word.
  | "ready"
  | "listening"
  | "speaking"
  | "thinking"
  | "asking"
  | "closing"
  | "muted";

export type CallStateLine = {
  /** The word after the dot. */
  word: string;
  /** The length of the call. Only Listening carries it. */
  time?: string;
  /** The accent for all but Closing (neutral) and Muted (danger). */
  dot: "accent" | "neutral" | "danger";
};

const words: Record<CallState, string> = {
  ready: "Ready",
  listening: "Listening",
  speaking: "Speaking",
  thinking: "Thinking",
  asking: "Asking",
  closing: "Closing…",
  muted: "Muted",
};

/** What the state line of a call says: the word, the time (Listening only) and the dot. */
export function callStateLine(state: CallState, time?: string): CallStateLine {
  return {
    word: words[state],
    time: state === "listening" ? time : undefined,
    dot:
      state === "closing" ? "neutral" : state === "muted" ? "danger" : "accent",
  };
}
