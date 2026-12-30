import type { Bridge } from "@heem/bridge";
import { rejectsDevice } from "../rejectsDevice";

/**
 * The page location of a device that another person has just paired: after the
 * clearing the set-up goes on with the voice step. The core keeps it for the
 * next starts (`VOICE_STEP_PAGE` in `crates/device-store`), whatever else the page
 * says, until the page says that the step is done: it was shown once, or home
 * has the voice already.
 */
export const voiceStepLocation = "setup_voice";
export const voiceStepDoneLocation = "setup_voice_done";

/** What the main window does as the core says who is signed in. */
export type SessionSteps = {
  /** Whether the set-up is on show. */
  inSetup: () => boolean;
  /** Only the voice step of the set-up is left. */
  toVoiceStep: () => void;
  /** The set-up is over, or was before: open the main screens. */
  toMain: () => void;
  /** Home removed this device: the page starts anew, with the set-up. */
  startAgain: () => void;
};

/**
 * Follow the sign-in of this device. A device with a kept sign-in opens the
 * main screens: on an authenticated welcome (a kept credential resumed), and,
 * offline, on the page location the core replays at start. An unpaired device
 * keeps the set-up, which gets welcomes that name no device. One that was
 * signed in and that home does not know any more goes back to the beginning,
 * also from the voice step at the end of the set-up. A lost connection changes
 * nothing.
 */
export function followSession(bridge: Bridge, steps: SessionSteps): () => void {
  let voiceStepLeft = false;
  let signedIn = false;
  const stops = [
    bridge.on("session.page_location", ({ location }) => {
      if (!steps.inSetup()) return;
      if (location === voiceStepLocation) {
        voiceStepLeft = true;
        signedIn = true;
        steps.toVoiceStep();
      } else if (location === "main" || location === voiceStepDoneLocation) {
        signedIn = true;
        steps.toMain();
      }
    }),
    bridge.on("signin.granted", () => {
      signedIn = true;
    }),
    bridge.on("session.welcome", (welcome) => {
      if (welcome.device) {
        signedIn = true;
        if (steps.inSetup() && !voiceStepLeft) steps.toMain();
      } else if (rejectsDevice(welcome) && (signedIn || !steps.inSetup())) {
        signedIn = false;
        steps.startAgain();
      }
    }),
  ];
  return () => {
    for (const stop of stops) stop();
  };
}
