// The size of the launcher window in each layout: the one it starts with, until
// a person drags an edge. In memory only.
import {
  launcherListSize,
  launcherSettingsSize,
  launcherWideSize,
} from "./launcherHost";

export type LauncherLayout = "list" | "wide" | "settings";
export type WindowSize = { width: number; height: number };

// A size may come back a pixel off on a scaled screen.
const same = (one: WindowSize, other: WindowSize) =>
  Math.abs(one.width - other.width) <= 1 &&
  Math.abs(one.height - other.height) <= 1;

export function layoutSizes() {
  const sizes: Record<LauncherLayout, WindowSize> = {
    list: launcherListSize,
    wide: launcherWideSize,
    settings: launcherSettingsSize,
  };
  // Every size the app itself gave the window. The window gets them later,
  // maybe when another layout shows already, so they never count as a choice.
  const given: WindowSize[] = [launcherListSize];
  return {
    of: (layout: LauncherLayout) => sizes[layout],
    /** The app gives the window this size, fitted to the screen. */
    giving(size: WindowSize) {
      if (!given.some((one) => same(one, size))) given.push(size);
    },
    /** The window has this size now. True when a person gave it. */
    resized(layout: LauncherLayout, size: WindowSize): boolean {
      if (given.some((one) => same(one, size))) return false;
      sizes[layout] = size;
      return true;
    },
  };
}
