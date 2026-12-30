import type { FullScreenSwitch } from "@heem/app-frame/platform";
import { TOUCHES } from "../touches";
import { keptChoice } from "./keptChoice";

export type BrowserFullScreen = FullScreenSwitch & {
  /**
   * While the switch is on, the first touch makes the page full screen: a browser
   * allows it only at a touch. Once for each load of the page, however often this
   * is called. Gives a function that stops it.
   */
  followFirstTouch(): () => void;
  /** Whoever comes next starts with it off. */
  forget(): void;
};

/** Opened from the Home Screen or as an installed app: no bars to hide. */
function runsWithoutBars(page: Document) {
  const view = page.defaultView;
  return (
    view?.matchMedia?.("(display-mode: standalone)").matches === true ||
    // Safari on an iPhone and an iPad.
    (view?.navigator as { standalone?: boolean } | undefined)?.standalone ===
      true
  );
}

/**
 * The switch "Full screen", kept in this browser. Whoever leaves full screen in
 * the browser's own way stays out until the page is loaded anew.
 *
 * Without the names that older Safari has for this: an iPad has the usual ones
 * since iPadOS 16.4, and an iPhone has none.
 */
export function createFullScreen(page: Document): BrowserFullScreen {
  const kept = keptChoice<"on">("heem.web-app.full-screen", ["on"]);
  const listeners = new Set<() => void>();
  /** What was asked for last. The browser may answer an earlier wish later. */
  let isWanted = false;
  let isEntering = false;
  /** The first touch since the page was loaded is still to come. */
  let isFirst = true;

  const isPossible = () =>
    page.fullscreenEnabled === true && !runsWithoutBars(page);
  const isOn = () => (isPossible() ? kept.read() === "on" : undefined);

  const leave = () => {
    isWanted = false;
    if (page.fullscreenElement) void page.exitFullscreen().catch(() => {});
  };

  const enter = async () => {
    isWanted = true;
    if (isEntering || page.fullscreenElement) return;
    isEntering = true;
    try {
      await page.documentElement.requestFullscreen({ navigationUI: "hide" });
      isFirst = false;
      if (!isWanted) leave();
    } catch {
      // Not every touch counts for a browser, such as one that scrolls. The next
      // one tries again.
    } finally {
      isEntering = false;
    }
  };

  const onTouch = () => {
    if (!isFirst) return;
    if (isOn()) void enter();
    // Switched on later, it goes full screen at that touch itself.
    else isFirst = false;
  };

  return {
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    isOn,
    choose(next) {
      kept.keep(next ? "on" : undefined);
      for (const listener of listeners) listener();
      if (next) void enter();
      else {
        isFirst = false;
        leave();
      }
    },
    followFirstTouch() {
      // Below the document, where the sound and the lock of the screen hear the
      // same touch: this uses the touch up, so it comes after them.
      const root = page.documentElement;
      for (const touch of TOUCHES) root.addEventListener(touch, onTouch, true);
      return () => {
        for (const touch of TOUCHES) {
          root.removeEventListener(touch, onTouch, true);
        }
      };
    },
    forget() {
      kept.keep(undefined);
      isFirst = false;
    },
  };
}
