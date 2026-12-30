import type { WebAppListeningApi } from "@heem/app-frame/platform";
import type { Bridge, DeviceWebAppListening, Envelope } from "@heem/bridge";
import type { BrowserSound } from "../sound/browserSound";

/** How long after a read that failed the switch is read again. */
export const READ_AGAIN_MS = 5000;

export type BrowserListening = WebAppListeningApi & {
  /**
   * The switch could not be read, so nobody listens: somebody may have switched
   * it off. It is read again and again meanwhile.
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
  let isOn: boolean | undefined;
  let isAsked = false;
  let isUnread = false;
  let readingAgain: ReturnType<typeof setTimeout> | undefined;
  /** Counts the touches: a choice that failed undoes no later one. */
  let choices = 0;
  /** Counts the reads. Only the last one counts. */
  let reads = 0;

  const listeningIn = async (asked: Promise<Envelope>) => {
    const { type, body } = await asked;
    if (type !== "device_copy.web_app_listening") {
      throw new Error("the switch for the wake word cannot be read or kept");
    }
    return (body as DeviceWebAppListening).while_page_in_view;
  };
  const follow = (next: boolean, isTouched: boolean) => {
    isOn = next;
    sound.setWakeWord(next, isTouched);
    for (const listener of listeners) listener();
  };
  const read = async (isTouched: boolean) => {
    clearTimeout(readingAgain);
    const thisRead = ++reads;
    let kept = false;
    let hasFailed = false;
    try {
      kept = await listeningIn(
        bridge.request("device_copy.web_app_listening_read", {}),
      );
    } catch (error) {
      hasFailed = true;
      console.warn("web app: nobody listens for the wake word", error);
    }
    if (choices > 0 || thisRead !== reads) return;
    isUnread = hasFailed;
    follow(kept, isTouched);
    if (hasFailed) readingAgain = setTimeout(readAgain, READ_AGAIN_MS);
  };
  const readAgain = () => {
    if (choices > 0) return;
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
      const before = isOn ?? false;
      const choice = ++choices;
      isUnread = false;
      // First: the touch is over once the copy has answered.
      follow(next, true);
      try {
        await listeningIn(
          bridge.request("device_copy.web_app_listening_choose", {
            while_page_in_view: next,
          }),
        );
      } catch (error) {
        if (choice === choices) follow(before, false);
        throw error;
      }
    },
  };
}
