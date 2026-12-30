// The recorder of the person's voice, on the microphone of the browser.
import type {
  EnrolmentRecorder,
  RecordedTake,
  RecorderFailure,
} from "@heem/screens";
import type { BrowserSound, SoundProblem } from "./browserSound";

const failures: Record<SoundProblem, RecorderFailure> = {
  refused: "microphone_not_allowed",
  no_microphone: "microphone_not_found",
  taken: "microphone_in_use",
  no_certificate: "no_certificate",
  // The microphone's sound goes through what the browser plays with.
  no_sound: "microphone_in_use",
};

/** What is told to those who listen. */
function listeners<Told extends unknown[]>() {
  const all = new Set<(...told: Told) => void>();
  return {
    tell: (...told: Told) => {
      for (const listener of [...all]) listener(...told);
    },
    add: (listener: (...told: Told) => void) => {
      all.add(listener);
      return () => void all.delete(listener);
    },
  };
}

export function createBrowserRecorder(
  sound: Pick<BrowserSound, "startTake" | "pauseRecording" | "endRecording">,
): EnrolmentRecorder {
  const levels = listeners<[levelDbfs: number]>();
  const takes = listeners<[take: RecordedTake]>();
  const pauses = listeners<[]>();
  const allowed = listeners<[]>();
  const failed = listeners<[reason: RecorderFailure]>();
  return {
    async start(kind) {
      sound.startTake(kind, {
        onRecorded(recorded) {
          if ("take" in recorded) takes.tell(recorded.take);
          else levels.tell(recorded.levelDbfs);
        },
        onPaused: () => pauses.tell(),
        onAllowed: () => allowed.tell(),
        onFailed: (problem) => failed.tell(failures[problem]),
      });
    },
    pause: sound.pauseRecording,
    cancel: sound.endRecording,
    async finish() {
      sound.endRecording();
    },
    onLevel: levels.add,
    onTake: takes.add,
    onPaused: pauses.add,
    onAllowed: allowed.add,
    onFailed: failed.add,
  };
}
