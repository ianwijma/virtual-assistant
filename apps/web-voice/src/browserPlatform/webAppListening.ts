import type { WebAppListeningApi } from "@heem/app-frame/platform";
import type { Bridge, DeviceWebAppListening } from "@heem/bridge";
import type { BrowserSound } from "../sound/browserSound";

/** How long after a read or a save that failed it is tried again. */
export const TRY_AGAIN_MS = 5000;

/** A read or a save that takes longer has failed. */
export const ANSWER_WAIT_MS = 5000;

/** A save that takes longer is told already while it runs. */
export const SLOW_SAVE_MS = 500;

/**
 * - `unread`: the switch could not be read, so nobody listens, since somebody may
 *   have switched it off. `isOn` is not known.
 * - `not_kept`: what somebody chose holds on this page, and is not saved yet.
 *
 * Both are tried again and again.
 */
export type ListeningFault = "unread" | "not_kept";

export type BrowserListening = WebAppListeningApi & {
  fault: () => ListeningFault | undefined;
  /**
   * Try again now what did not work. Call it at a touch, which then counts for
   * the browser. It changes no choice.
   */
  tryAgain: () => void;
};

/**
 * The switch that lets the wake word be heard, kept in the saved copy of this
 * browser, and what it does to the sound. It is read once somebody follows it.
 * The core says what holds while nobody chose. From the first choice on the page
 * does what was chosen last, whatever becomes of saving it.
 */
export function createWebAppListening(
  bridge: Bridge,
  sound: Pick<BrowserSound, "setWakeWord" | "takeTouch">,
): BrowserListening {
  const listeners = new Set<() => void>();
  let isOn: boolean | undefined;
  let fault: ListeningFault | undefined;
  let isAsked = false;
  /** Somebody chose on this page: nothing is read any more. */
  let hasChosen = false;
  let isSaving = false;
  /** Counts the reads. Only the last one counts. */
  let reads = 0;
  let tryingAgain: ReturnType<typeof setTimeout> | undefined;

  const tell = () => {
    for (const listener of listeners) listener();
  };

  /** What the copy says. Undefined when it could not, or not in time. */
  const answerTo = async (
    type:
      | "device_copy.web_app_listening_read"
      | "device_copy.web_app_listening_choose",
    body: object,
  ) => {
    let deadline: ReturnType<typeof setTimeout> | undefined;
    try {
      const answer = await Promise.race([
        bridge.request(type, body as DeviceWebAppListening),
        new Promise<undefined>((resolve) => {
          deadline = setTimeout(() => resolve(undefined), ANSWER_WAIT_MS);
        }),
      ]);
      if (answer?.type === "device_copy.web_app_listening") {
        return (answer.body as DeviceWebAppListening).while_page_in_view;
      }
    } catch {
      // As when it could not.
    } finally {
      clearTimeout(deadline);
    }
    console.warn(`web app: no good answer to ${type}`);
    return undefined;
  };

  const later = (what: () => void) => {
    clearTimeout(tryingAgain);
    tryingAgain = setTimeout(() => {
      // The page is gone, or another one's. Who follows it next asks anew.
      if (listeners.size > 0) what();
      else if (!hasChosen) isAsked = false;
    }, TRY_AGAIN_MS);
  };

  const read = async (isTouched: boolean) => {
    clearTimeout(tryingAgain);
    const thisRead = ++reads;
    const kept = await answerTo("device_copy.web_app_listening_read", {});
    if (hasChosen || thisRead !== reads) return;
    isOn = kept;
    fault = kept === undefined ? "unread" : undefined;
    sound.setWakeWord(kept ?? false, isTouched);
    tell();
    if (fault) later(() => void read(false));
  };

  /** One at a time, so that what was chosen last is also saved last. */
  const save = async () => {
    if (isSaving) return;
    clearTimeout(tryingAgain);
    isSaving = true;
    // Most saves are over before anybody could read that they are not.
    const slow = setTimeout(() => {
      fault = "not_kept";
      tell();
    }, SLOW_SAVE_MS);
    let sent: boolean | undefined;
    let kept: boolean | undefined;
    do {
      sent = isOn;
      kept = await answerTo("device_copy.web_app_listening_choose", {
        while_page_in_view: sent,
      });
    } while (sent !== isOn);
    clearTimeout(slow);
    isSaving = false;
    fault = kept === sent ? undefined : "not_kept";
    tell();
    if (fault) later(() => void save());
  };

  return {
    subscribe(listener) {
      listeners.add(listener);
      if (!isAsked) {
        isAsked = true;
        void read(false);
      }
      return () => listeners.delete(listener);
    },
    isOn: () => isOn,
    fault: () => fault,
    tryAgain() {
      if (hasChosen) return void save();
      // First: the touch is over once the copy has answered.
      sound.takeTouch();
      void read(true);
    },
    choose(next) {
      hasChosen = true;
      isOn = next;
      if (fault === "unread") fault = undefined;
      sound.setWakeWord(next, true);
      tell();
      void save();
    },
  };
}
