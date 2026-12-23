declare global {
  interface Window {
    /** Added by the Android shell (MainActivity). Absent in a browser. */
    HeemKiosk?: { hold(): void; release(): void };
  }
}

/**
 * Asks Android to hold the tablet in the app (lock task). Does nothing in a
 * browser or a desktop app, where the shell has no such interface.
 */
export function enterKiosk(): void {
  window.HeemKiosk?.hold();
}

/** Asks Android to let the tablet leave the app again. The same no-op elsewhere. */
export function leaveKiosk(): void {
  window.HeemKiosk?.release();
}
