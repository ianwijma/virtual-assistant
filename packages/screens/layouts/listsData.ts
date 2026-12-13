import type { HouseholdList } from "@heem/bridge";

/** One checklist as the lists layout reads it (`/lists/checklists`). */
export type ChecklistRowData = {
  title: string;
  summary: string;
  is_private: boolean;
  open: boolean;
  items: { text: string; done: boolean }[];
};

/** One note as the lists layout reads it (`/lists/notes`). */
export type NoteRowData = {
  title: string;
  text: string;
  changed: string;
};

/** One line of any list, for the long list (`/lists/long_rows`). */
export type LongRowData = {
  title: string;
  description: string;
};

export type ListsData = {
  lists: {
    checklists: ChecklistRowData[];
    notes: NoteRowData[];
    long_rows: LongRowData[];
  };
};

/** Maps what `device_copy.lists` holds to the data model of the lists layout. */
export function listsDataModel(lists: readonly HouseholdList[]): ListsData {
  const checklists: ChecklistRowData[] = [];
  const notes: NoteRowData[] = [];
  const longRows: LongRowData[] = [];
  for (const list of lists) {
    for (const line of list.lines) {
      longRows.push({ title: line.item_text, description: list.list_name });
    }
    if (list.list_kind === "note") {
      notes.push({
        title: list.list_name,
        text: list.lines.map((line) => line.item_text).join(", "),
        changed: "",
      });
    } else {
      const left = list.lines.filter((line) => !line.ticked).length;
      checklists.push({
        title: list.list_name,
        summary: `${left} left of ${list.lines.length}`,
        is_private: list.owner !== undefined,
        open: false,
        items: list.lines.map((line) => ({
          text: line.item_text,
          done: line.ticked,
        })),
      });
    }
  }
  return { lists: { checklists, notes, long_rows: longRows } };
}
