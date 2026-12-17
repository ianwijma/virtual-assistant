import list from "./list.json";
import lists from "./lists.json";
import timers from "./timers.json";

export type BundledLayout = {
  screen: string;
  layout_version: number;
  min_a2ui_catalog: number;
  a2ui_layout: Record<string, unknown>[];
};

/** The bundled layout of each of our screens, by name. */
export const bundledLayouts: Record<string, BundledLayout> = {
  timers: timers as BundledLayout,
  lists: lists as BundledLayout,
  list: list as BundledLayout,
};
