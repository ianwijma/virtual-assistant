// The size of the launcher window in each layout: the one it starts with, until
// a person drags an edge. In memory only.
import {
  launcherAreaSize,
  launcherListSize,
  launcherSettingsSize,
  launcherWideSize,
} from "./launcherHost";

export type LauncherLayout = "list" | "wide" | "area" | "settings";
export type WindowSize = { width: number; height: number };

// A size may come back a pixel off on a scaled screen.
const same = (one: WindowSize, other: WindowSize) =>
  Math.abs(one.width - other.width) <= 1 &&
  Math.abs(one.height - other.height) <= 1;

export function layoutSizes() {
  const sizes: Record<LauncherLayout, WindowSize> = {
    list: launcherListSize,
    wide: launcherWideSize,
    area: launcherAreaSize,
    settings: launcherSettingsSize,
  };
  // The sizes the app gave the window that it does not have yet, oldest first.
  // They land later, maybe when another layout shows already, and are no choice
  // of the person. Once one has landed, a person can choose that size too.
  let onTheirWay: WindowSize[] = [];
  return {
    of: (layout: LauncherLayout) => sizes[layout],
    /** The app gives the window, `now` this large, a size fitted to the screen. */
    giving(size: WindowSize, now: WindowSize) {
      // It has that size, or gets it already: nothing lands for this one.
      if (!same(onTheirWay.at(-1) ?? now, size)) onTheirWay.push(size);
    },
    /** The window has this size now. True when a person gave it. */
    resized(layout: LauncherLayout, size: WindowSize): boolean {
      const landed = onTheirWay.findIndex((one) => same(one, size));
      if (landed >= 0) {
        // Those before it were passed over.
        onTheirWay = onTheirWay.slice(landed + 1);
        return false;
      }
      sizes[layout] = size;
      return true;
    },
  };
}
