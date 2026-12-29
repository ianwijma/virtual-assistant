/**
 * The web app works in one tab of a browser at a time (decision 2580). A Web
 * Lock says which tab has the place, also while that tab is paused, and without
 * home. A browser without Web Locks gives every tab the place, and the saved
 * copy alone tells an older tab that it lost it.
 */

/** How long a new page waits for one that is still going away, as on a reload. */
export const PLACE_WAIT_MS = 1000;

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
  };

  const loseIt = () => {
    drop();
    become({ at: "elsewhere" });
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
    let isGranted = false;
    locks
      .request(
        lockName,
        // The browser allows no `signal` with `steal`.
        how === "now" ? { steal: true } : { signal: waiting.signal },
        () => {
          clearTimeout(timer);
          // Asked again or left meanwhile: the lock is free again at once.
          if (thisAsk !== asks) return;
          isGranted = true;
          withdraw = undefined;
          // Held until this settles.
          return new Promise<void>((resolve) => {
            unlock = resolve;
            give();
          });
        },
      )
      .catch((error: unknown) => {
        clearTimeout(timer);
        if (thisAsk !== asks) return;
        // Stolen, or still held after the wait.
        if (isGranted || (error as Error).name === "AbortError") loseIt();
        else {
          console.warn("web app: the browser gives no lock", error);
          give();
        }
      });
  };

  /** Whether the lock is still this tab's, asked of the browser itself. */
  const isStillOurs = async (manager: LockManager) => {
    // The id the browser knows this tab by, found with a lock of its own.
    ownClientId ??= manager.request(
      `${lockName}.tab.${crypto.randomUUID()}`,
      async (own) =>
        (await manager.query()).held?.find(({ name }) => name === own?.name)
          ?.clientId,
    ) as Promise<string | undefined>;
    const own = await ownClientId;
    const { held } = await manager.query();
    return (
      !own ||
      !!held?.some(
        ({ name, clientId }) => name === lockName && clientId === own,
      )
    );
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
    /** The page came up: take the place when no other tab holds it. */
    open() {
      if (place.at === "asking") take("when_free");
    },
    /** "Use here": take it from whoever has it, also from a paused tab. */
    takeHere() {
      take("now");
    },
    /** The core of `turn` heard that a newer tab has the saved copy. */
    lost(turn: number) {
      if (isTurn(turn)) loseIt();
    },
    /** The core of `turn` is closed for good: another tab may have the place. */
    free(turn: number) {
      if (!isTurn(turn)) return;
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
      let isOurs = true;
      try {
        // Without a lock there is nothing to look at: no Web Locks, or freed.
        if (locks && unlock) isOurs = await isStillOurs(locks);
      } catch (error) {
        // The lock and the saved copy still tell a tab that lost its place.
        console.warn(
          "web app: the browser did not say who has the lock",
          error,
        );
      }
      if (thisAsk !== asks || place.at !== "here") return;
      if (!isOurs) loseIt();
      else if (isVisible && thisLook === looks) {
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
