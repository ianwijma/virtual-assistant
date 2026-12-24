import type { HouseholdList } from "@heem/bridge";
import type { IsWaiting, PersonData } from "./listsData";

/** One line of an open checklist (`/checklists/0/items`). */
export type ChecklistItemData = {
  item_id: string;
  text: string;
  done: boolean;
  /** Who added the line; none when the person is not known. */
  added_by?: PersonData;
  /** A change of the line waits to be sent. */
  waiting: boolean;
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
    /** Who saved it and when, such as "Alex · 28 November". */
    changed: string;
  }[];
};

/** A day as the note's quiet line writes it, such as "28 November". */
function dayWords(at: number): string {
  return new Date(at).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
  });
}

/**
 * Maps one list of `device_copy.lists` to the data model of the `list` layout.
 * `people` holds the household by id, for the avatars of who added a line.
 */
export function listDataModel(
  list: HouseholdList | undefined,
  people: Readonly<Record<string, PersonData>> = {},
  isWaiting: IsWaiting = () => false,
): ListData {
  if (!list) return { checklists: [], notes: [] };
  if (list.list_kind === "note") {
    const last = list.lines[list.lines.length - 1];
    const who = last?.added_by ? people[last.added_by]?.name : undefined;
    const changed = last
      ? [who, last.added_at ? dayWords(last.added_at) : undefined]
          .filter(Boolean)
          .join(" · ")
      : "";
    return {
      checklists: [],
      notes: [
        {
          list_id: list.list_id,
          title: list.list_name,
          text: list.lines.map((line) => line.item_text).join("\n"),
          changed,
        },
      ],
    };
  }
  return {
    checklists: [
      {
        list_id: list.list_id,
        title: list.list_name,
        items: list.lines.map((line) => {
          const person = line.added_by ? people[line.added_by] : undefined;
          const key = `list:${list.list_id}/item:${line.item_id}`;
          return {
            item_id: line.item_id,
            text: line.item_text,
            done: line.ticked,
            waiting: isWaiting((recordKey) => recordKey === key),
            ...(person ? { added_by: person } : {}),
          };
        }),
      },
    ],
    notes: [],
  };
}
