import { invoke } from "@tauri-apps/api/core";

declare global {
  interface Window {
    /** Added by the Android shell (MainActivity). Absent in a browser. */
    HeemKiosk?: { hold(): void };
  }
}

/**
 * Asks Android to hold the tablet in the app (lock task). Does nothing in a
 * browser or a desktop app, where the shell has no such interface.
 */
export function enterKiosk(): void {
  window.HeemKiosk?.hold();
}

/**
 * Asks the app to let the tablet leave again. It does so only once, right
 * after the server accepted an admin's code, and fails otherwise.
 */
export function leaveKiosk(): Promise<void> {
  return invoke("leave_kiosk");
}
