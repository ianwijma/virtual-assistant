import {
  ChatCircle,
  ClipboardText,
  ClockCounterClockwise,
  GearSix,
  House,
  ListChecks,
  Sparkle,
  Timer,
} from "@heem/assets/icons";
import type { TabArea } from "@heem/ui";

/** One area of the app: a place the bar or the side bar can open. */
export type ScreenArea = TabArea;

/** Every area, in the order the all-areas sheet and the side bar list them. */
export const screenAreas: ScreenArea[] = [
  { key: "overview", label: "Overview", icon: House },
  { key: "assistant", label: "Assistant", icon: Sparkle },
  { key: "timeline", label: "Timeline", icon: ClockCounterClockwise },
  { key: "chat", label: "Chat", icon: ChatCircle },
  { key: "lists", label: "Lists", icon: ListChecks },
  { key: "timers", label: "Timers", icon: Timer },
  { key: "clipboard", label: "Clipboard", icon: ClipboardText },
  { key: "settings", label: "Settings", icon: GearSix },
];

/** A new person's four: Overview, the assistant, Timeline and Chat. */
export const defaultBarKeys: string[] = [
  "overview",
  "assistant",
  "timeline",
  "chat",
];

/**
 * Put an area in a slot of the bar (1 to 4). An area that is already on the
 * bar swaps places with the one it replaces.
 */
export function placeInSlot(
  barKeys: string[],
  slot: number,
  areaKey: string,
): string[] {
  const at = slot - 1;
  if (at < 0 || at >= barKeys.length) return barKeys;
  const next = [...barKeys];
  const was = next.indexOf(areaKey);
  if (was >= 0) next[was] = next[at];
  next[at] = areaKey;
  return next;
}
