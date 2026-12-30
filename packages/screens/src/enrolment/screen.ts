// The contract between the enrolment flow (useEnrolment) and the views.
// The flow works out which screen shows; the views only draw it.
import { useWidthClass } from "../layout/width";
import type { RecorderFailure } from "./recorder";

/**
 * Which app draws the screen: the desktop shows a microphone picker, and a
 * browser has words of its own.
 */
export type EnrolmentApp = "desktop" | "phone" | "browser";

/** Whether the app draws it as on a phone. A browser does so while it is narrow. */
export function useDrawnAsPhone(app: EnrolmentApp | undefined): boolean {
  const isNarrow = useWidthClass() === "narrow";
  return app === "phone" || (app === "browser" && isNarrow);
}

/** One wake word to record, with the assistant it belongs to. */
export type WakeWordName = { phrase: string; assistantName: string };

/** A label in the steps strip above the recording card. */
export type StripStep = { label: string; state: "done" | "current" | "todo" };

/** What the person says in the running take. */
export type TakePrompt =
  | { kind: "sentence"; number: number; total: number; text: string }
  | {
      kind: "wake_word";
      phrase: string;
      assistantName: string;
      number: number;
      total: number;
      /** True from the second assistant on: "Bo’s wake word · 3 of 5". */
      namesAssistant: boolean;
    };

/** One dot below the recording card. */
export type TakeDot = "done" | "current" | "paused" | "todo";

/** The figure on the recording screens: the assistant whose wake word comes next. */
export type FigureOnScreen = {
  assistantName: string;
  pose: "idle" | "listening" | "thinking";
};

export type EnrolmentScreen =
  /** Screens 1 and 18: nothing recorded. `deleted` shows "Your voice is deleted." */
  | { kind: "start"; wakeWords: WakeWordName[]; deleted: boolean }
  /** Screen 4. */
  | {
      kind: "microphone_failed";
      reason: RecorderFailure;
      /** Names the assistant in the banner "Juno cannot use the microphone." */
      assistantName?: string;
    }
  /** Screens 5 to 9. */
  | {
      kind: "recording";
      strip: StripStep[];
      prompt: TakePrompt;
      dots: TakeDot[];
      figure: FigureOnScreen;
      paused: boolean;
      /** Screen 9: the "Stop recording?" sheet over the recording. */
      confirmStop: boolean;
    }
  /** Screen 10. `quiet` are the names of the very quiet recordings, in order. */
  | { kind: "very_quiet"; quiet: string[]; fineCount: number }
  /** Screen 11. */
  | { kind: "sending"; assistantName: string }
  /** Screen 12. */
  | { kind: "done"; assistantName: string }
  /** Screens 13a and 13b. */
  | { kind: "not_saved"; why: "connection_lost" | "refused" }
  /** Screens 14 and 17. `since` is a Timestamp (ms). */
  | {
      kind: "recorded";
      since: number;
      assistantName: string;
      confirmDelete: boolean;
      /** The core refused to delete: a warning banner at the top. */
      deleteRefused: boolean;
    }
  /** Screen 15. */
  | { kind: "new_wake_word"; wakeWords: WakeWordName[] }
  /** Screen 16. */
  | { kind: "record_again"; wakeWords: WakeWordName[] };

/** What the views can ask of the flow. Each button calls one of these. */
export type EnrolmentActions = {
  start: () => void;
  pause: () => void;
  continueRecording: () => void;
  startAgain: () => void;
  askStop: () => void;
  keepRecording: () => void;
  stop: () => void;
  sendAnyway: () => void;
  tryAgain: () => void;
  finishDone: () => void;
  recordAgain: () => void;
  askDelete: () => void;
  keepVoice: () => void;
  deleteVoice: () => void;
  openSystemSettings: () => void;
  showCertificate: () => void;
  back: () => void;
};
