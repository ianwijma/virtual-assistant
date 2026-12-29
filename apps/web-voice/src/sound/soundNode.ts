// What the page and its audio worklet (soundWorklet.ts) agree on.

export const SOUND_NODE = "heem-sound";

/** What the page tells the worklet. */
export type ToWorklet =
  /** The way to the core. */
  | { core: MessagePort }
  /** The microphone goes to the core, in this time of listening. Null: not. */
  | { listening: number | null }
  /** It is not used any more. */
  | { isOver: true };
