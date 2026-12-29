// What the page and its audio worklet (soundWorklet.ts) agree on.

export const SOUND_NODE = "heem-sound";

/** What the page tells the worklet. */
export type ToWorklet =
  /** The way to the core. */
  | { core: MessagePort }
  /** Whether the microphone may be heard. */
  | { isHeard: boolean };
