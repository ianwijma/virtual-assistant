/**
 * Where a browser keeps its key. All pages of one home share it. A sign-out and
 * a reset leave it: the browser is still the same one after that.
 */
const BROWSER_KEY = "heem.browser-key";

/** The server uses no shorter one. */
const SHORTEST = 32;

/**
 * The random key by which home knows this browser again, made once. Every page
 * that signs in from a browser sends it. It is no sign-in, and is never logged.
 * None without lasting storage.
 */
export function browserKey(): string | undefined {
  try {
    const kept = localStorage.getItem(BROWSER_KEY);
    if (kept && kept.length >= SHORTEST) return kept;
    const made = Array.from(
      crypto.getRandomValues(new Uint8Array(32)),
      (byte) => byte.toString(16).padStart(2, "0"),
    ).join("");
    localStorage.setItem(BROWSER_KEY, made);
    return made;
  } catch {
    return undefined;
  }
}
