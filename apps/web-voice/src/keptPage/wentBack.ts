/** Not with a prefix that `clearBrowser` clears: the page would go round and round. */
const WENT_BACK_KEY = "heem.web-app-went-back";

/**
 * Notes that this tab goes back to an older page by itself. False when it did so
 * before, or when the browser cannot keep that: then only a press does it.
 */
export function noteWentBack(): boolean {
  try {
    if (sessionStorage.getItem(WENT_BACK_KEY) !== null) return false;
    sessionStorage.setItem(WENT_BACK_KEY, "once");
    return true;
  } catch {
    return false;
  }
}
