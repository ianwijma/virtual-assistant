import type { WebAppListeningApi } from "@heem/app-frame/platform";
import type { Bridge, DeviceWebAppListening, Envelope } from "@heem/bridge";
import type { BrowserSound } from "../sound/browserSound";

/**
 * The switch that lets the wake word be heard, kept in the saved copy of this
 * browser, and what it does to the sound. It is read once somebody follows it:
 * only the app of a person does.
 */
export function createWebAppListening(
  bridge: Bridge,
  sound: Pick<BrowserSound, "setWakeWord">,
): WebAppListeningApi {
  const listeners = new Set<() => void>();
  let isOn: boolean | undefined;
  let isAsked = false;
  /** Counts the touches: a choice that failed undoes no later one. */
  let choices = 0;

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
  const read = async () => {
    let kept = false;
    try {
      kept = await listeningIn(
        bridge.request("device_copy.web_app_listening_read", {}),
      );
    } catch (error) {
      console.warn("web app: nobody listens for the wake word", error);
    }
    if (choices === 0) follow(kept, false);
  };

  return {
    subscribe(listener) {
      listeners.add(listener);
      if (!isAsked) {
        isAsked = true;
        void read();
      }
      return () => listeners.delete(listener);
    },
    isOn: () => isOn,
    async choose(next) {
      const before = isOn ?? false;
      const choice = ++choices;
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
