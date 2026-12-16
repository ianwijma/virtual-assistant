import type { HouseholdList } from "@heem/bridge";

/** One line of an open checklist (`/checklists/0/items`). */
export type ChecklistItemData = {
  item_id: string;
  text: string;
  done: boolean;
};

/** The data model of the `list` layout: one open entry, a checklist or a note. */
export type ListData = {
  /** One entry while the open list is a checklist; none otherwise. */
  checklists: {
    list_id: string;
    title: string;
    items: ChecklistItemData[];
  }[];
  /** One entry while the open list is a note; none otherwise. */
  notes: {
    list_id: string;
    title: string;
    /** The lines of the note, one under the other. */
    text: string;
    changed: string;
  }[];
};

/** Maps one list of `device_copy.lists` to the data model of the `list` layout. */
export function listDataModel(list: HouseholdList | undefined): ListData {
  if (!list) return { checklists: [], notes: [] };
  if (list.list_kind === "note") {
    return {
      checklists: [],
      notes: [
        {
          list_id: list.list_id,
          title: list.list_name,
          text: list.lines.map((line) => line.item_text).join("\n"),
          changed: "",
        },
      ],
    };
  }
  return {
    checklists: [
      {
        list_id: list.list_id,
        title: list.list_name,
        items: list.lines.map((line) => ({
          item_id: line.item_id,
          text: line.item_text,
          done: line.ticked,
        })),
      },
    ],
    notes: [],
  };
}
