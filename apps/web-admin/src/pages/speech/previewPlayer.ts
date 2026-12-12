// One voice preview at a time: a new preview stops the one playing, and the
// sound of an older request that arrives late is dropped.

export type PreviewPlayer = {
  /** Stops the preview playing, then runs this one. Resolves when it ends or is stopped. */
  start: (run: (signal: AbortSignal) => Promise<void>) => Promise<void>;
  /** Stops the preview playing, if any. */
  stop: () => void;
};

export function createPreviewPlayer(): PreviewPlayer {
  let playing: AbortController | undefined;
  const stop = () => {
    playing?.abort();
    playing = undefined;
  };
  return {
    stop,
    async start(run) {
      stop();
      const mine = new AbortController();
      playing = mine;
      try {
        await run(mine.signal);
      } finally {
        if (playing === mine) playing = undefined;
      }
    },
  };
}
