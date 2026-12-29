import type { PageAddresses } from "@heem/app-frame/platform";

/** Where the server has the web app. Each page has its address under it. */
const START = "/app/";

/** How far back an entry knows the pages before it. */
const KEPT_PAGES = 50;

/** How long the browser may take to go back to the page that still shows. */
const RETURN_WAIT_MS = 500;

/** What each entry of the browser's history holds. It outlives a reload. */
type EntryState = {
  /** Where it stands among the entries of the web app. */
  heemEntry?: number;
  /** The addresses before it, the nearest first. */
  heemBefore?: string[];
  /**
   * The first page once more, on top of its own entry. A Back there would leave
   * Heem, and with this one it can close a sheet. With nothing open a Back goes
   * on from the entry below at once.
   */
  isFirstAgain?: boolean;
};

const stateNow = () => (history.state ?? {}) as EntryState;

const read = () => {
  const { pathname } = window.location;
  if (!pathname.startsWith(START)) return undefined;
  return pathname.slice(START.length).replace(/\/+$/, "") || undefined;
};

/** The dev server reads `?state=` from the address each time a core opens. */
const urlOf = (path: string) =>
  import.meta.env.DEV ? path + window.location.search : path;

/** The page begins again for somebody else: no question holds that up. */
let isBeginningAgain = false;

/**
 * Takes what belongs to a person out of the address, before the page begins
 * again for whoever comes next.
 */
export function forgetAddress() {
  isBeginningAgain = true;
  const { heemEntry } = stateNow();
  history.replaceState({ heemEntry }, "", urlOf(START));
}

/**
 * The browser's history as the frame sees it. To leave out Back and Forward
 * between pages, always take the place of the entry in `show`.
 */
export function createPageAddresses(): PageAddresses {
  // The entry of the page that shows.
  let entry = 0;
  // The person was asked already, or no question is needed.
  let isAllowed = false;
  // The page that shows is on the second entry of the first page.
  let isFirstAgain = false;
  // The first page, as it is called now: its address may have been replaced.
  let shown = "";

  // Made once, before anything comes after the first page: a new entry drops
  // what Forward would go to.
  const hold = () => {
    const { heemBefore = [] } = stateNow();
    if (isFirstAgain || heemBefore.length > 0) return;
    entry += 1;
    isFirstAgain = true;
    const state: EntryState = { heemEntry: entry, isFirstAgain };
    shown = window.location.href;
    history.pushState(state, "", shown);
  };

  const show = (address: string, inPlace: boolean) => {
    const path = START + address;
    const isThere = path === window.location.pathname;
    const { heemEntry, heemBefore = [] } = stateNow();
    if (isThere && heemEntry !== undefined) return;
    if (inPlace || isThere) {
      const state: EntryState = { heemEntry: entry, heemBefore, isFirstAgain };
      history.replaceState(state, "", urlOf(path));
      if (isFirstAgain) shown = window.location.href;
      return;
    }
    const left = read();
    if (left !== undefined) hold();
    const before = left === undefined ? heemBefore : [left, ...heemBefore];
    entry += 1;
    isFirstAgain = false;
    const state: EntryState = {
      heemEntry: entry,
      heemBefore: before.slice(0, KEPT_PAGES),
    };
    history.pushState(state, "", urlOf(path));
  };

  const goBack = (steps: number) => {
    isAllowed = true;
    history.go(-steps);
  };

  const onChange: PageAddresses["onChange"] = ({ holdsInput, leave, goTo }) => {
    entry = stateNow().heemEntry ?? 0;
    isFirstAgain = stateNow().isFirstAgain ?? false;
    shown = window.location.href;
    isAllowed = false;
    isBeginningAgain = false;
    // The browser goes back to the page that still shows: nothing to follow.
    let isReturning = false;
    let returnWait: ReturnType<typeof setTimeout> | undefined;
    // An entry that the web app did not make is the newest one.
    const entryNow = () => stateNow().heemEntry ?? entry + 1;

    const comeBack = () => {
      const steps = entry - entryNow();
      isReturning = steps !== 0;
      if (!isReturning) return;
      history.go(steps);
      // Someone who pressed Back twice is further away than that.
      returnWait = setTimeout(comeBack, RETURN_WAIT_MS);
    };

    const stopWaitingForTouch = () => {
      window.removeEventListener("pointerdown", onTouch, true);
      window.removeEventListener("keydown", onTouch, true);
    };
    const onTouch = () => {
      stopWaitingForTouch();
      comeBack();
    };
    /**
     * On the lower entry of the first page, so the person means what was before
     * Heem. With nothing there the browser stays, and does not say so. Whoever
     * goes on here is put back on the upper entry, which keeps Forward.
     */
    const leaveHeem = () => {
      history.replaceState(stateNow(), "", shown);
      window.addEventListener("pointerdown", onTouch, true);
      window.addEventListener("keydown", onTouch, true);
      history.back();
    };

    const onPop = () => {
      if (stateNow().isFirstAgain) shown = window.location.href;
      const arrived = entryNow();
      const steps = arrived - entry;
      stopWaitingForTouch();
      if (steps === 0) {
        clearTimeout(returnWait);
        isReturning = false;
        return;
      }
      if (isReturning) return;
      const follow = () => {
        isAllowed = false;
        if (isFirstAgain && steps < 0) {
          leaveHeem();
          return;
        }
        entry = arrived;
        isFirstAgain = stateNow().isFirstAgain ?? false;
        goTo(read());
      };
      if (isAllowed) {
        follow();
        return;
      }
      let isAsking = false;
      let mayGo = false;
      leave(read(), () => {
        if (!isAsking) {
          mayGo = true;
          return;
        }
        isAllowed = true;
        // From where it stands by then.
        history.go(arrived - entry);
      });
      isAsking = !mayGo;
      if (mayGo) follow();
      else comeBack();
    };
    // Out of Heem no page can ask, only the browser itself.
    const onUnload = (event: BeforeUnloadEvent) => {
      if (!isBeginningAgain && holdsInput()) event.preventDefault();
    };
    window.addEventListener("popstate", onPop);
    window.addEventListener("beforeunload", onUnload);
    return () => {
      clearTimeout(returnWait);
      stopWaitingForTouch();
      window.removeEventListener("popstate", onPop);
      window.removeEventListener("beforeunload", onUnload);
    };
  };

  return {
    read,
    show,
    before: () => stateNow().heemBefore ?? [],
    goBack,
    hold,
    onChange,
  };
}
