import type { PinnedArea } from "@heem/bridge";
import { defaultBarKeys, screenAreas } from "./areas";

/** A bar slot that holds one list has the key `list:<id>`. */
const LIST_KEY_PREFIX = "list:";

/** The slot key of a list. */
export function listSlotKey(listId: string): string {
  return `${LIST_KEY_PREFIX}${listId}`;
}

/** The list id of a slot key, or nothing when the key is not a list's. */
export function listIdOfSlotKey(key: string): string | undefined {
  return key.startsWith(LIST_KEY_PREFIX)
    ? key.slice(LIST_KEY_PREFIX.length)
    : undefined;
}

/** The four as the `pinned_areas` setting holds them: a row per place. */
export function keysToPinnedAreas(keys: readonly string[]): PinnedArea[] {
  return keys.slice(0, 4).map((key, at) => {
    const listId = listIdOfSlotKey(key);
    return listId === undefined
      ? { pin_position: at + 1, pinned_kind: "area", pinned_key: key }
      : { pin_position: at + 1, pinned_kind: "list", pinned_key: listId };
  });
}

/**
 * The four slot keys of a saved `pinned_areas` value, in place order. Nothing
 * when the value is not a list of pinned entries.
 */
export function pinnedAreasToKeys(value: unknown): string[] | undefined {
  if (!Array.isArray(value) || value.length === 0) return undefined;
  const entries: PinnedArea[] = [];
  for (const entry of value) {
    if (
      typeof entry !== "object" ||
      entry === null ||
      typeof entry.pin_position !== "number" ||
      typeof entry.pinned_key !== "string" ||
      (entry.pinned_kind !== "area" &&
        entry.pinned_kind !== "list" &&
        entry.pinned_kind !== "module_screen")
    )
      return undefined;
    entries.push(entry as PinnedArea);
  }
  return entries
    .sort((a, b) => a.pin_position - b.pin_position)
    .map((entry) =>
      entry.pinned_kind === "list"
        ? listSlotKey(entry.pinned_key)
        : entry.pinned_key,
    );
}

/**
 * The four as they are drawn. A slot that points at a list the device no
 * longer holds, or at an area that does not exist, falls back to the default
 * of its place (or the next default not on the bar yet).
 */
export function resolveBarKeys(
  keys: readonly string[],
  listIds: ReadonlySet<string>,
  defaults: readonly string[] = defaultBarKeys,
  /** The areas this app has. */
  areas: readonly { key: string }[] = screenAreas,
): string[] {
  const valid = (key: string) => {
    const listId = listIdOfSlotKey(key);
    return listId === undefined
      ? areas.some((area) => area.key === key)
      : listIds.has(listId);
  };
  const used = new Set(keys.filter(valid));
  return keys.map((key, at) => {
    if (valid(key)) return key;
    const fallback = [defaults[at], ...defaults].find(
      (candidate) => candidate !== undefined && !used.has(candidate),
    );
    if (fallback === undefined) return key;
    used.add(fallback);
    return fallback;
  });
}
