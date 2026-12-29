import type { Kiosk } from "@heem/app-frame/platform";
import { invoke } from "@tauri-apps/api/core";

declare global {
  interface Window {
    /** Added by the Android shell (MainActivity). Absent in a browser. */
    HeemKiosk?: { hold(): void };
  }
}

export const tauriKiosk: Kiosk = {
  /**
   * Asks Android to hold the tablet in the app (lock task). Does nothing in a
   * browser or a desktop app, where the shell has no such interface.
   */
  hold: () => window.HeemKiosk?.hold(),
  leave: () => invoke("leave_kiosk"),
  leaveIfSwitchedOff: () => invoke("leave_kiosk_if_switched_off"),
};
