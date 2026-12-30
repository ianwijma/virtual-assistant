/**
 * The web app works in one tab of a browser at a time (decision 2580). A Web
 * Lock says which tab has the place, also while that tab is paused, and without
 * home. The lock decides, and a tab that loses it first looks who has it. A
 * browser without Web Locks gives every tab the place, and the saved copy alone
 * tells an older tab that it lost it.
 */

/** How long a new page waits for one that is still going away, as on a reload. */
export const PLACE_WAIT_MS = 1000;

// A copy that is taken this often in this time is not taken back any more.
const TAKEN_LIMIT = 3;
const TAKEN_WINDOW_MS = 10_000;

/**
 * - `asking`: not known yet whether this tab gets the place. Nothing shows.
 * - `here`: it has it. Each time is a new `turn`, with a core of its own.
 *   `isSure` is off from when the page is hidden until it has looked again.
 * - `elsewhere`: another tab has it. Only the person brings it back, so that two
 *   tabs never end each other's connection over and over.
 */
export type Place =
  | { at: "asking" }
  | { at: "here"; turn: number; isSure: boolean }
  | { at: "elsewhere" };

export type TabPlace = ReturnType<typeof createTabPlace>;

export function createTabPlace(
  locks: LockManager | undefined,
  lockName: string,
) {
  let place: Place = { at: "asking" };
  let turns = 0;
  // Counts the asks. An answer to an older one is ignored.
  let asks = 0;
  // Counts the naps and looks, so that a slow look never shows a hidden page.
  let looks = 0;
  let unlock: (() => void) | undefined;
  let withdraw: (() => void) | undefined;
  // The lock was let go because the core is closed for good.
  let isFreed = false;
  let takenAt: number[] = [];
  let ownClientId: Promise<string | undefined> | undefined;
  const listeners = new Set<() => void>();

  const become = (next: Place) => {
    place = next;
    for (const listener of listeners) listener();
  };
  const isTurn = (turn: number) => place.at === "here" && place.turn === turn;
  const give = () => become({ at: "here", turn: ++turns, isSure: true });

  /** Let go of the lock, and of a request that still waits for it. */
  const drop = () => {
    asks++;
    withdraw?.();
    unlock?.();
    withdraw = undefined;
    unlock = undefined;
    isFreed = false;
  };

  const loseIt = () => {
    drop();
    become({ at: "elsewhere" });
  };

  /** Who holds the lock, asked of the browser. Nothing when it cannot say. */
  const whoHolds = async (manager: LockManager) => {
    try {
      // The id the browser knows this tab by, found with a lock of its own.
      ownClientId ??= manager.request(
        `${lockName}.tab.${crypto.randomUUID()}`,
        async (own) =>
          (await manager.query()).held?.find(({ name }) => name === own?.name)
            ?.clientId,
      ) as Promise<string | undefined>;
      const own = await ownClientId;
      const { held } = await manager.query();
      const lock = held?.find(({ name }) => name === lockName);
      if (!lock) return "nobody";
      return lock.clientId === own ? "ours" : "another";
    } catch (error) {
      ownClientId = undefined;
      console.warn("web app: the browser did not say who has the lock", error);
      return undefined;
    }
  };

  /** The lock is gone, or did not come in time. This never steals. */
  const lookAgain = async (manager: LockManager) => {
    drop();
    const thisAsk = asks;
    become({ at: "asking" });
    const who = await whoHolds(manager);
    if (thisAsk !== asks) return;
    // "ours" is a grant of our own that the browser is still letting go.
    if (who === "nobody" || who === "ours") take("when_free");
    else become({ at: "elsewhere" });
  };

  const take = (how: "when_free" | "now") => {
    drop();
    const thisAsk = asks;
    become({ at: "asking" });
    if (!locks) {
      give();
      return;
    }
    const waiting = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    if (how === "when_free") {
      timer = setTimeout(() => waiting.abort(), PLACE_WAIT_MS);
      withdraw = () => {
        clearTimeout(timer);
        waiting.abort();
      };
    }
    locks
      .request(
        lockName,
        // The browser allows no `signal` with `steal`.
        how === "now" ? { steal: true } : { signal: waiting.signal },
        async () => {
          clearTimeout(timer);
          // Asked again or left meanwhile: the lock is free again at once.
          if (thisAsk !== asks) return;
          // Another tab may have stolen it before this ran. A core started now
          // would take the saved copy from that tab.
          const who = await whoHolds(locks);
          if (thisAsk !== asks) return;
          if (who === "another" || who === "nobody") {
            lookAgain(locks);
            return;
          }
          withdraw = undefined;
          // Held until this settles.
          await new Promise<void>((resolve) => {
            unlock = resolve;
            give();
          });
        },
      )
      .catch((error: unknown) => {
        clearTimeout(timer);
        if (thisAsk !== asks || isFreed) return;
        // Stolen, let go by the browser, or still held after the wait.
        if ((error as Error).name === "AbortError") lookAgain(locks);
        else {
          console.warn("web app: the browser gives no lock", error);
          give();
        }
      });
  };

  const doze = () => {
    looks++;
    if (place.at === "here" && place.isSure) {
      become({ ...place, isSure: false });
    }
  };

  return {
    get: () => place,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    /** Whether `turn` has the place, and has looked since the page was hidden. */
    isSure: (turn: number) =>
      place.at === "here" && place.turn === turn && place.isSure,
    /** The page came up: take the place when no other tab holds it. */
    open() {
      if (place.at === "asking") take("when_free");
    },
    /** "Use here": take it from whoever has it, also from a paused tab. */
    takeHere() {
      takenAt = [];
      // A write that the older core began lands before ours opens (IndexedDB). A
      // save that still waits in its worker goes with it, as when a tab is closed.
      take("now");
    },
    /** The core of `turn` heard that the saved copy was taken from it. */
    async lost(turn: number) {
      if (!isTurn(turn)) return;
      const manager = unlock ? locks : undefined;
      const who = manager ? await whoHolds(manager) : "another";
      if (place.at !== "here" || place.turn !== turn) return;
      const now = Date.now();
      takenAt = [...takenAt.filter((at) => now - at < TAKEN_WINDOW_MS), now];
      if (!manager || who === "another" || takenAt.length >= TAKEN_LIMIT) {
        loseIt();
      } else if (who === "nobody") {
        // The browser took the lock away, and no other tab has it: ask again.
        lookAgain(manager);
      } else {
        // With the lock, a new core takes the copy back: the tab that took it
        // has lost the lock and closes its core.
        become({ ...place, turn: ++turns });
      }
    },
    /**
     * Whether `turn` has the place right now, asked of the browser: a tab that
     * was paused does not know yet that it lost it.
     */
    async has(turn: number) {
      if (!isTurn(turn)) return false;
      const who = locks && unlock ? await whoHolds(locks) : "ours";
      return isTurn(turn) && who !== "another" && who !== "nobody";
    },
    /** The same, and the browser says so. Never true without Web Locks. */
    async holdsLock(turn: number) {
      if (!isTurn(turn) || !locks || !unlock) return false;
      return (await whoHolds(locks)) === "ours" && isTurn(turn);
    },
    /** The core of `turn` is closed for good: another tab may have the place. */
    free(turn: number) {
      if (!isTurn(turn)) return;
      isFreed = true;
      unlock?.();
      unlock = undefined;
    },
    /** The page goes away. One that lost its place stays that way. */
    leave() {
      if (place.at === "elsewhere") return;
      drop();
      become({ at: "asking" });
    },
    /** The page is hidden: nothing of the app shows until it has looked. */
    doze,
    /** The page woke up: look whether it still has the place. */
    async wake(isVisible: boolean) {
      if (place.at !== "here") return;
      doze();
      const thisAsk = asks;
      const thisLook = looks;
      // Without a lock there is nothing to look at: no Web Locks, or freed.
      const who = locks && unlock ? await whoHolds(locks) : "ours";
      if (thisAsk !== asks || place.at !== "here") return;
      // Freed while we looked: "Try again" stays, whoever has the lock now.
      if (locks && !isFreed && (who === "another" || who === "nobody")) {
        lookAgain(locks);
      } else if (isVisible && thisLook === looks) {
        become({ ...place, isSure: true });
      }
    },
  };
}

/**
 * Keep `place` in step with the life of the page. Gives a function that stops it
 * and lets go of the place.
 */
export function followPage(place: TabPlace): () => void {
  const isVisible = () => document.visibilityState === "visible";
  const visibility = () => {
    if (isVisible()) place.wake(true);
    else place.doze();
  };
  // Chrome, after it froze the page.
  const resume = () => place.wake(isVisible());
  // A page in the back/forward cache holds nothing, so that the cache may keep
  // it and no other tab is told of a page nobody sees.
  const hide = () => place.leave();
  const show = (event: PageTransitionEvent) => {
    if (!event.persisted) return;
    if (place.get().at === "here") place.wake(isVisible());
    else place.open();
  };
  document.addEventListener("visibilitychange", visibility);
  document.addEventListener("resume", resume);
  window.addEventListener("pagehide", hide);
  window.addEventListener("pageshow", show);
  place.open();
  return () => {
    document.removeEventListener("visibilitychange", visibility);
    document.removeEventListener("resume", resume);
    window.removeEventListener("pagehide", hide);
    window.removeEventListener("pageshow", show);
    place.leave();
  };
}
