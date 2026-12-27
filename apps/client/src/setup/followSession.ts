import type { Bridge } from "@heem/bridge";

/**
 * The page location of a device that another person has just paired: after the
 * clearing the set-up goes on with the voice step, once. The core keeps it for
 * the next start (`VOICE_STEP_PAGE` in `storage/mod.rs`).
 */
const voiceStepLocation = "setup_voice";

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
 * keeps the set-up. One that home does not know any more goes back to it.
 * A lost connection changes nothing.
 */
export function followSession(bridge: Bridge, steps: SessionSteps): () => void {
  let voiceStepLeft = false;
  const stops = [
    bridge.on("session.page_location", (body) => {
      if (!steps.inSetup()) return;
      if (body.location === "main") steps.toMain();
      if (body.location === voiceStepLocation) {
        voiceStepLeft = true;
        steps.toVoiceStep();
      }
    }),
    bridge.on("session.welcome", (body) => {
      if (!body.device) {
        if (!steps.inSetup()) steps.startAgain();
      } else if (steps.inSetup() && !voiceStepLeft) steps.toMain();
    }),
  ];
  return () => {
    for (const stop of stops) stop();
  };
}
