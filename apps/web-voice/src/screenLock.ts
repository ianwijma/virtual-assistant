import { TOUCHES } from "./touches";

/**
 * Whether the browser keeps the screen on. `refused`: it does not want to now,
 * such as on a low battery. `unsupported`: it cannot, or not on a page without a
 * trusted certificate.
 */
export type ScreenLockState = "held" | "refused" | "unsupported";

export interface ScreenLock {
  /**
   * Undefined while it is not known, or once the browser let go. A refusal stays
   * until the browser holds the screen, so that what tells it does not flicker.
   */
  state(): ScreenLockState | undefined;
  /** Called when the state changed. Gives a function that stops it. */
  subscribe(listener: () => void): () => void;
  /** Let the screen turn off again. */
  close(): void;
}

/**
 * How long after the browser let go or refused it is asked again, so that it
 * never spins. Only a second refusal in a row counts as one.
 */
export const ASK_AGAIN_MS = 1000;

/**
 * Asks the browser to keep the screen on for as long as the page is visible. The
 * browser lets go by itself when the page is hidden, and may do so at any time.
 * After a refusal each touch asks again.
 */
export function createScreenLock(
  page: Document,
  /** `navigator.wakeLock`, which not every browser has. */
  wakeLock: WakeLock | undefined,
): ScreenLock {
  const listeners = new Set<() => void>();
  let state: ScreenLockState | undefined = wakeLock ? undefined : "unsupported";
  let lock: WakeLockSentinel | undefined;
  /** Counts what makes an answer that is still on its way too late. */
  let turn = 0;
  let isAsking = false;
  let hasRefused = false;
  let askingAgain: ReturnType<typeof setTimeout> | undefined;

  const tell = (next: ScreenLockState | undefined) => {
    if (next === state) return;
    state = next;
    for (const listener of listeners) listener();
  };

  const release = (given: WakeLockSentinel) =>
    void given.release().catch(() => {});

  const askLater = () => {
    askingAgain = setTimeout(ask, ASK_AGAIN_MS);
  };

  const ask = async () => {
    clearTimeout(askingAgain);
    if (!wakeLock || lock || isAsking || page.visibilityState !== "visible") {
      return;
    }
    turn += 1;
    const asked = turn;
    isAsking = true;
    try {
      const given = await wakeLock.request("screen");
      if (asked !== turn) return release(given);
      isAsking = false;
      hasRefused = false;
      lock = given;
      given.addEventListener("release", () => {
        if (lock !== given) return;
        lock = undefined;
        // First: whoever is told may close it.
        askLater();
        tell(undefined);
      });
      tell("held");
    } catch {
      if (asked !== turn) return;
      isAsking = false;
      if (hasRefused) tell("refused");
      else askLater();
      hasRefused = true;
    }
  };

  const letGo = () => {
    turn += 1;
    isAsking = false;
    clearTimeout(askingAgain);
    const held = lock;
    lock = undefined;
    if (held) release(held);
  };

  const onVisibility = () => {
    if (page.visibilityState === "visible") {
      void ask();
      return;
    }
    letGo();
    if (state === "held") tell(undefined);
  };
  const onTouch = () => {
    if (hasRefused) void ask();
  };
  page.addEventListener("visibilitychange", onVisibility);
  for (const touch of TOUCHES) page.addEventListener(touch, onTouch, true);
  void ask();

  return {
    state: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    close() {
      page.removeEventListener("visibilitychange", onVisibility);
      for (const touch of TOUCHES) {
        page.removeEventListener(touch, onTouch, true);
      }
      letGo();
      listeners.clear();
    },
  };
}
