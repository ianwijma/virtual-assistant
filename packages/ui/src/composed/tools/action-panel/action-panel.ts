import { type MenuMoveKey, nextMenuIndex } from "../../../core/menu/menu";

/** The panel has a search line only where it holds more than this many actions. */
export const searchLineAbove = 8;

/** What the logic needs to know of an action. */
export type PanelEntry = {
  id: string;
  label: string;
  /** Cannot work now: skipped by the arrows, its key does nothing. */
  disabled?: boolean;
  /** A line that only tells (the tray's connection line): never highlighted. */
  statusContent?: unknown;
  /** The key hint in plain words: `Ctrl P`, `Ctrl ⇧ C`, `Ctrl ⌫`, or `↵`. */
  keyHint?: string;
};

export type PanelGroup<Entry extends PanelEntry = PanelEntry> = {
  actions: Entry[];
};

/** An action the arrows can land on and a key can run. */
export function isReachable(entry: PanelEntry): boolean {
  return !entry.disabled && entry.statusContent === undefined;
}

/** How many actions the panel holds (lines that only tell are not actions). */
export function countActions(groups: readonly PanelGroup[]): number {
  return groups.reduce(
    (sum, group) =>
      sum +
      group.actions.filter((entry) => entry.statusContent === undefined).length,
    0,
  );
}

/** The search line shows with a keyboard, for more than eight actions. */
export function showsSearchLine(
  groups: readonly PanelGroup[],
  touch: boolean,
): boolean {
  return !touch && countActions(groups) > searchLineAbove;
}

/** Typing narrows the list: the actions whose words hold the typed words. */
export function filterGroups<Entry extends PanelEntry>(
  groups: readonly PanelGroup<Entry>[],
  query: string,
): PanelGroup<Entry>[] {
  const words = query.trim().toLowerCase();
  if (!words) return [...groups];
  return groups
    .map((group) => ({
      actions: group.actions.filter(
        (entry) =>
          entry.statusContent === undefined &&
          entry.label.toLowerCase().includes(words),
      ),
    }))
    .filter((group) => group.actions.length > 0);
}

export function flatten<Entry extends PanelEntry>(
  groups: readonly PanelGroup<Entry>[],
): Entry[] {
  return groups.flatMap((group) => group.actions);
}

/** The first action that can be reached, or undefined when none can. */
export function firstReachableId(
  entries: readonly PanelEntry[],
): string | undefined {
  return entries.find(isReachable)?.id;
}

/** The action a move key lands on: dimmed ones are skipped. */
export function moveHighlight(
  entries: readonly PanelEntry[],
  fromId: string | undefined,
  key: MenuMoveKey,
): string | undefined {
  const from = entries.findIndex((entry) => entry.id === fromId);
  const to = nextMenuIndex(
    entries.map((entry) => !isReachable(entry)),
    from,
    key,
  );
  return entries[to]?.id ?? fromId;
}

type KeyPress = Pick<KeyboardEvent, "key" | "ctrlKey" | "shiftKey">;

// The words of a hint, as the key the browser reports.
const namedKeys: Record<string, string> = { Space: " ", "⌫": "Backspace" };

/** True when the pressed keys are the ones the hint shows. `↵` is Enter's own. */
export function matchesHint(hint: string, press: KeyPress): boolean {
  const words = hint.split(" ");
  if (words[0] !== "Ctrl" || !press.ctrlKey) return false;
  const wantsShift = words.includes("⇧");
  const last = words[words.length - 1] ?? "";
  const key = namedKeys[last] ?? last;
  if (key === "Ctrl" || key === "⇧") return false;
  const isLetter = key.length === 1 && key.toLowerCase() !== key.toUpperCase();
  // A letter needs Shift only when the hint shows it; a sign like + comes with its own.
  if (isLetter && wantsShift !== press.shiftKey) return false;
  return press.key.toLowerCase() === key.toLowerCase();
}

/**
 * True when the search line keeps the key for editing its own text: Ctrl+Backspace
 * (delete a word) and Ctrl+A (select all), while there is text in the line.
 */
export function searchKeepsKey(press: KeyPress, text: string): boolean {
  if (text === "" || !press.ctrlKey) return false;
  const key = press.key.toLowerCase();
  return key === "backspace" || key === "a";
}

/** The action whose Ctrl key was pressed. A dimmed action never answers. */
export function actionOfKey<Entry extends PanelEntry>(
  entries: readonly Entry[],
  press: KeyPress,
): Entry | undefined {
  return entries.find(
    (entry) =>
      isReachable(entry) &&
      entry.keyHint !== undefined &&
      matchesHint(entry.keyHint, press),
  );
}
