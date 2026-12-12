/** A filter chip: set when it holds a value. */
export type FilterState = { name: string; value?: string };

/** An undo has an Undo button of its own; only an undone entry has none. */
export function canUndo(kind: "change" | "undo" | "undone"): boolean {
  return kind !== "undone";
}

/** True while at least one filter is set, which is when Clear shows. */
export function hasFilter(filters: FilterState[]): boolean {
  return filters.some((filter) => filter.value !== undefined);
}

/** The filters with every value removed, as Clear leaves them. */
export function clearedFilters(filters: FilterState[]): FilterState[] {
  return filters.map(({ name }) => ({ name }));
}
