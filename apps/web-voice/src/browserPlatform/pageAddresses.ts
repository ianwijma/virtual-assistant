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
   * The same page as the entry before it, for the Back that closes a sheet. It
   * stays when the sheet is closed in another way, and is then passed over.
   */
  isForSheet?: boolean;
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
  // That entry is the one for a sheet.
  let isForSheet = false;

  const show = (address: string, inPlace: boolean) => {
    const path = START + address;
    const isThere = path === window.location.pathname;
    const { heemEntry, heemBefore = [] } = stateNow();
    if (isThere && heemEntry !== undefined) return;
    if (inPlace || isThere) {
      const state: EntryState = { heemEntry: entry, heemBefore };
      history.replaceState(state, "", urlOf(path));
      isForSheet = false;
      return;
    }
    const left = read();
    const before = left === undefined ? heemBefore : [left, ...heemBefore];
    // The new page takes the place of an entry for a sheet.
    if (!isForSheet) entry += 1;
    const state: EntryState = {
      heemEntry: entry,
      heemBefore: before.slice(0, KEPT_PAGES),
    };
    if (isForSheet) history.replaceState(state, "", urlOf(path));
    else history.pushState(state, "", urlOf(path));
    isForSheet = false;
  };

  const goBack = (steps: number) => {
    isAllowed = true;
    history.go(-steps - (isForSheet ? 1 : 0));
  };

  const hold = () => {
    if (isForSheet) return;
    entry += 1;
    isForSheet = true;
    const { heemBefore } = stateNow();
    const state: EntryState = { heemEntry: entry, heemBefore, isForSheet };
    history.pushState(state, "", window.location.href);
  };

  const onChange: PageAddresses["onChange"] = ({ holdsInput, leave, goTo }) => {
    entry = stateNow().heemEntry ?? 0;
    isForSheet = stateNow().isForSheet ?? false;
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

    const onPop = () => {
      const arrived = entryNow();
      const steps = arrived - entry;
      if (steps === 0) {
        clearTimeout(returnWait);
        isReturning = false;
        return;
      }
      if (isReturning) return;
      const follow = () => {
        // From an entry for a sheet that is closed already: this is the same
        // page, so the person means the one before it.
        const isSamePage = isForSheet && steps === -1;
        entry = arrived;
        isForSheet = stateNow().isForSheet ?? false;
        isAllowed = isSamePage;
        if (isSamePage) history.back();
        else goTo(read());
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
        history.go(steps);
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
