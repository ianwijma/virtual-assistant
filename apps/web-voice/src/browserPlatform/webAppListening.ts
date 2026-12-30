import type { WebAppListeningApi } from "@heem/app-frame/platform";
import type { Bridge, DeviceWebAppListening, Envelope } from "@heem/bridge";
import type { BrowserSound } from "../sound/browserSound";

/** How long after a read that failed the switch is read again. */
export const READ_AGAIN_MS = 5000;

/** How long after "off" was not kept it is saved again. */
export const SAVE_AGAIN_MS = 5000;

/** A read that takes longer has failed. */
export const READ_WAIT_MS = 5000;

export type BrowserListening = WebAppListeningApi & {
  /**
   * The switch could not be read, so nobody listens: somebody may have switched
   * it off. It is read again and again meanwhile, and `isOn` is not known.
   */
  isUnread: () => boolean;
  /**
   * Read it again now, and listen only when it is on. Call it at a touch, which
   * then counts for the browser. It changes no choice.
   */
  readAtTouch: () => void;
};

/**
 * The switch that lets the wake word be heard, kept in the saved copy of this
 * browser, and what it does to the sound. It is read once somebody follows it.
 * The core says what holds while nobody chose.
 */
export function createWebAppListening(
  bridge: Bridge,
  sound: Pick<BrowserSound, "setWakeWord" | "takeTouch">,
): BrowserListening {
  const listeners = new Set<() => void>();
  /** What the page does now. */
  let isOn: boolean | undefined;
  /** What the copy said last. Undefined until it said something. */
  let stored: boolean | undefined;
  let savingAgain: ReturnType<typeof setTimeout> | undefined;
  let isAsked = false;
  let isUnread = false;
  let readingAgain: ReturnType<typeof setTimeout> | undefined;
  /** Counts the touches: a choice that failed undoes no later one. */
  let choices = 0;
  /** Counts the reads. Only the last one counts, and none before a choice. */
  let reads = 0;

  const listeningIn = async (asked: Promise<Envelope>) => {
    const { type, body } = await asked;
    if (type !== "device_copy.web_app_listening") {
      throw new Error("the switch for the wake word cannot be read or kept");
    }
    return (body as DeviceWebAppListening).while_page_in_view;
  };
  const follow = (next: boolean | undefined, isTouched: boolean) => {
    isOn = next;
    isUnread = next === undefined;
    sound.setWakeWord(next ?? false, isTouched);
    for (const listener of listeners) listener();
  };
  const keep = async (next: boolean) => {
    stored = await listeningIn(
      bridge.request("device_copy.web_app_listening_choose", {
        while_page_in_view: next,
      }),
    );
  };
  /** Until it is kept, or somebody chooses anew: a new page must know it too. */
  const keepOffLater = (choice: number) => {
    savingAgain = setTimeout(() => {
      if (choice !== choices || listeners.size === 0) return;
      keep(false).catch(() => {
        if (choice === choices) keepOffLater(choice);
      });
    }, SAVE_AGAIN_MS);
  };
  /** Nobody listens, and nobody is told that it is switched off. */
  const followUnread = () => {
    follow(undefined, false);
    clearTimeout(readingAgain);
    readingAgain = setTimeout(readAgain, READ_AGAIN_MS);
  };
  const read = async (isTouched: boolean) => {
    clearTimeout(readingAgain);
    const thisRead = ++reads;
    let deadline: ReturnType<typeof setTimeout> | undefined;
    let kept: boolean | undefined;
    try {
      kept = await Promise.race([
        listeningIn(bridge.request("device_copy.web_app_listening_read", {})),
        new Promise<never>((_, reject) => {
          deadline = setTimeout(
            () => reject(new Error("the switch was not read in time")),
            READ_WAIT_MS,
          );
        }),
      ]);
    } catch (error) {
      console.warn("web app: nobody listens for the wake word", error);
    }
    clearTimeout(deadline);
    if (thisRead !== reads) return;
    if (kept === undefined) return followUnread();
    stored = kept;
    follow(kept, isTouched);
  };
  const readAgain = () => {
    // The page is gone, or it is another one's. Who follows it next asks anew.
    if (listeners.size === 0) isAsked = false;
    else void read(false);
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
    isUnread: () => isUnread,
    readAtTouch() {
      // First: the touch is over once the copy has answered.
      sound.takeTouch();
      void read(true);
    },
    async choose(next) {
      const choice = ++choices;
      reads++;
      clearTimeout(readingAgain);
      clearTimeout(savingAgain);
      // First: the touch is over once the copy has answered.
      follow(next, true);
      try {
        await keep(next);
      } catch (error) {
        if (choice === choices) {
          // Whoever switched it off is never heard again because of a failure.
          if (!next) keepOffLater(choice);
          else if (stored === undefined) followUnread();
          else follow(stored, false);
        }
        throw error;
      }
    },
  };
}
