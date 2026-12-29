// The one way in which the web app is cleared, and the note of a clearing that is
// not finished. The note is what `pending_reset.json` is for the installed app:
// a page that starts and finds it clears the browser before it opens the copy.
import type { ResetKind } from "@heem/screens";

const NOTE_KEY = "heem.web-app.pending-reset";

/**
 * What the web app keeps outside its saved copy: its own keys, and those of the
 * shared screens. The admin panel has the same address and so the same storage:
 * its keys (`heem.tab`, `heem.typed`) must never match.
 */
const OWN_KEY_PREFIXES = [
  "heem.web-app.",
  "heem.glance_bars.",
  "heem.notifications.",
];

/** Nothing when the browser blocks it. */
function storageOf(kind: "localStorage" | "sessionStorage") {
  try {
    return window[kind];
  } catch {
    return undefined;
  }
}

/** Note that this browser is to be cleared, before anything opens the copy. */
export function noteReset(kind: ResetKind) {
  try {
    storageOf("localStorage")?.setItem(NOTE_KEY, kind);
  } catch (error) {
    // The clearing goes on. Only a page that starts after it failed does not
    // know of it.
    console.warn("web app: the browser did not keep the note", error);
  }
}

export function isResetNoted(): boolean {
  return Boolean(storageOf("localStorage")?.getItem(NOTE_KEY));
}

/**
 * Clear all that the web app keeps in this browser. Rejects when the browser did
 * not clear the copy: the rest then stays too, with the note.
 * `forgetPerson` takes what others can see outside the page. It goes first, so
 * that it is gone also when the copy is not.
 */
export async function clearBrowser(
  clearCopy: () => Promise<void>,
  forgetPerson: () => Promise<void>,
) {
  await forgetPerson();
  await clearCopy();
  for (const kind of ["localStorage", "sessionStorage"] as const) {
    const storage = storageOf(kind);
    for (const key of Object.keys(storage ?? {})) {
      if (OWN_KEY_PREFIXES.some((prefix) => key.startsWith(prefix))) {
        storage?.removeItem(key);
      }
    }
  }
}
