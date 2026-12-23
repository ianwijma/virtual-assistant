// The enrolment recorder and the closed cards of this device, through the
// commands of apps/client/src-tauri/src/enrolment.rs and closed_cards.rs. Not
// wired anywhere yet: the app passes them to the enrolment screens.

import type {
  ClosedCards,
  EnrolmentRecorder,
  RecordedTake,
  RecorderFailure,
} from "@heem/screens";

type TakePayload = {
  frames: { samples: number[] }[];
  very_quiet: boolean;
  cut_at_limit: boolean;
};

/** Subscribes to an event of the recorder; gives a function that stops it. */
function listenTo<Payload>(
  eventName: string,
  listener: (payload: Payload) => void,
): () => void {
  let stop: (() => void) | undefined;
  let stopped = false;
  void import("@tauri-apps/api/event").then(({ listen }) =>
    listen<Payload>(eventName, (event) => listener(event.payload)).then(
      (unlisten) => {
        if (stopped) unlisten();
        else stop = unlisten;
      },
    ),
  );
  return () => {
    stopped = true;
    stop?.();
  };
}

async function command(name: string, args?: Record<string, unknown>) {
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke(name, args);
}

/** The recorder of the desktop and the phone. */
export function tauriEnrolmentRecorder(): EnrolmentRecorder {
  return {
    start: (kind) => command("enrolment_recorder_start", { take_kind: kind }),
    pause: () => void command("enrolment_recorder_pause"),
    cancel: () => void command("enrolment_recorder_cancel"),
    finish: () => command("enrolment_recorder_finish"),
    onLevel: (listener) =>
      listenTo<{ level_dbfs: number }>("heem-enrolment:level", (payload) =>
        listener(payload.level_dbfs),
      ),
    onTake: (listener) =>
      listenTo<TakePayload>("heem-enrolment:take", (payload) => {
        const take: RecordedTake = {
          frames: payload.frames,
          veryQuiet: payload.very_quiet,
          cutAtLimit: payload.cut_at_limit,
        };
        listener(take);
      }),
    onFailed: (listener) =>
      listenTo<{ reason: RecorderFailure }>(
        "heem-enrolment:failed",
        (payload) => listener(payload.reason),
      ),
  };
}

/**
 * Opens this app's page in the phone's settings, where the microphone can be
 * allowed ("Open settings", screen 4). Android only; nothing else to do on
 * failure, the person still has "Try again".
 */
export function openAppSettings() {
  void command("open_app_settings").catch(() => {});
}

/** The cards this person put away, kept in the device store. */
export function tauriClosedCards(): ClosedCards {
  return {
    async isClosed(cardName) {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<boolean>("card_closed", { cardName });
    },
    close: (cardName) => command("card_close", { cardName }),
    async closedWakeWordPhrases() {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<string[]>("closed_wake_word_phrases");
    },
    closeWakeWordCard: (wakeWordPhrase) =>
      command("wake_word_card_close", { wakeWordPhrase }),
  };
}
