// What the enrolment flow needs from the device: the recorder of takes and the
// cards a person put away. The app gives the real ones (Tauri commands); the
// fakes here are in memory, for the demo and tests.

import type { RecordedTake } from "./plan";

export type { RecordedTake } from "./plan";

/** Why the microphone could not record. The last two only in a browser. */
export type RecorderFailure =
  | "microphone_not_allowed"
  | "microphone_not_found"
  /** Another app has it, or the browser cannot open it now. */
  | "microphone_in_use"
  /** The browser does not trust the certificate of home. */
  | "no_certificate";

/** Records one take at a time, on the desktop and the phone alike. */
export interface EnrolmentRecorder {
  /** Record ONE take: waits for speech, ends by itself, then gives it to `onTake`. */
  start(kind: "sentence" | "wake_word"): Promise<void>;
  /** Drop the running take. The wake word stays muted. */
  pause(): void;
  /** Drop the running take. The wake word listens again. */
  cancel(): void;
  /** The run is over. */
  finish(): Promise<void>;
  /** The level of the sound, in dBFS. Gives a function that stops listening. */
  onLevel(listener: (levelDbfs: number) => void): () => void;
  onTake(listener: (take: RecordedTake) => void): () => void;
  onFailed(listener: (reason: RecorderFailure) => void): () => void;
  /** The device itself dropped the running take, such as a page out of view. */
  onPaused?(listener: () => void): () => void;
  /** The person allowed the microphone after `onFailed` had said that it is not. */
  onAllowed?(listener: () => void): () => void;
}

/** The cards a person put away on this device. */
export interface ClosedCards {
  isClosed(cardName: string): Promise<boolean>;
  close(cardName: string): Promise<void>;
  /** The wake words whose "new wake word" card is closed. */
  closedWakeWordPhrases(): Promise<string[]>;
  /** Closes the "new wake word" card of one wake word. */
  closeWakeWordCard(wakeWordPhrase: string): Promise<void>;
}

export type FakeRecorderOptions = {
  /** The take numbers (1 from the first take) that come out very quiet. */
  veryQuietTakes?: number[];
  /** Fail with this reason on the first start instead of recording. */
  failWith?: RecorderFailure;
  /** Milliseconds from start to the take. Default 600. */
  takeAfterMs?: number;
};

/** A recorder that makes up a level and a take a moment after each start. */
export function fakeEnrolmentRecorder(
  options: FakeRecorderOptions = {},
): EnrolmentRecorder {
  const takeAfterMs = options.takeAfterMs ?? 600;
  const levelListeners = new Set<(levelDbfs: number) => void>();
  const takeListeners = new Set<(take: RecordedTake) => void>();
  const failedListeners = new Set<(reason: RecorderFailure) => void>();
  let timers: ReturnType<typeof setTimeout>[] = [];
  let takeNumber = 0;

  const stopTimers = () => {
    for (const timer of timers) clearTimeout(timer);
    timers = [];
  };

  return {
    async start() {
      stopTimers();
      if (options.failWith) {
        const reason = options.failWith;
        timers.push(
          setTimeout(() => {
            for (const listener of failedListeners) listener(reason);
          }, 0),
        );
        return;
      }
      const number = ++takeNumber;
      for (const fraction of [0.25, 0.5, 0.75]) {
        timers.push(
          setTimeout(() => {
            for (const listener of levelListeners) {
              listener(-40 + Math.round(Math.random() * 30));
            }
          }, takeAfterMs * fraction),
        );
      }
      timers.push(
        setTimeout(() => {
          const veryQuiet = options.veryQuietTakes?.includes(number) ?? false;
          for (const listener of takeListeners) {
            listener({
              frames: [{ samples: [0, 0, 0] }],
              veryQuiet,
              cutAtLimit: false,
            });
          }
        }, takeAfterMs),
      );
    },
    pause: stopTimers,
    cancel: stopTimers,
    async finish() {
      stopTimers();
    },
    onLevel(listener) {
      levelListeners.add(listener);
      return () => levelListeners.delete(listener);
    },
    onTake(listener) {
      takeListeners.add(listener);
      return () => takeListeners.delete(listener);
    },
    onFailed(listener) {
      failedListeners.add(listener);
      return () => failedListeners.delete(listener);
    },
  };
}

/** Closed cards kept in memory. */
export function fakeClosedCards(
  closed: string[] = [],
  closedPhrases: string[] = [],
): ClosedCards {
  const names = new Set(closed);
  const phrases = new Set(closedPhrases);
  return {
    isClosed: async (cardName) => names.has(cardName),
    close: async (cardName) => {
      names.add(cardName);
    },
    closedWakeWordPhrases: async () => [...phrases],
    closeWakeWordCard: async (wakeWordPhrase) => {
      phrases.add(wakeWordPhrase);
    },
  };
}
