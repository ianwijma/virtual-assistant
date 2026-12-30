/**
 * Whether the browser keeps the screen on. `refused`: it does not want to now,
 * such as on a low battery. `unsupported`: it cannot, or not on a page without a
 * trusted certificate.
 */
export type ScreenLockState = "held" | "refused" | "unsupported";

export interface ScreenLock {
  /** Undefined while the browser has not answered, and while the page is hidden. */
  state(): ScreenLockState | undefined;
  /** Called when the state changed. Gives a function that stops it. */
  subscribe(listener: () => void): () => void;
  /** Let the screen turn off again. */
  close(): void;
}

/** How long after the browser let go it is asked again, so that it never spins. */
export const ASK_AGAIN_MS = 1000;

/**
 * Asks the browser to keep the screen on for as long as the page is visible. The
 * browser lets go by itself when the page is hidden, and may do so at any time.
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
  let askingAgain: ReturnType<typeof setTimeout> | undefined;

  const tell = (next: ScreenLockState | undefined) => {
    if (next === state) return;
    state = next;
    for (const listener of listeners) listener();
  };

  const release = (given: WakeLockSentinel) =>
    void given.release().catch(() => {});

  const ask = async () => {
    clearTimeout(askingAgain);
    if (!wakeLock || lock || page.visibilityState !== "visible") return;
    turn += 1;
    const asked = turn;
    try {
      const given = await wakeLock.request("screen");
      if (asked !== turn) return release(given);
      lock = given;
      given.addEventListener("release", () => {
        if (lock !== given) return;
        lock = undefined;
        // First: whoever is told may close it.
        askingAgain = setTimeout(ask, ASK_AGAIN_MS);
        tell(undefined);
      });
      tell("held");
    } catch {
      if (asked === turn) tell("refused");
    }
  };

  const letGo = () => {
    turn += 1;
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
    if (wakeLock) tell(undefined);
  };
  page.addEventListener("visibilitychange", onVisibility);
  void ask();

  return {
    state: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    close() {
      page.removeEventListener("visibilitychange", onVisibility);
      letGo();
      listeners.clear();
    },
  };
}
