import type {
  Bridge,
  DeviceListSaved,
  HouseholdList,
  Messages,
} from "@heem/bridge";
import { type LineChange, lineChanges } from "./noteChanges";

/** What a note's edit form holds when Save is pressed. */
export type NoteEdit = { name: string; kind: string; text: string };

export type NoteSaved = {
  /** Every change was saved. */
  saved: boolean;
  /**
   * The list as editing began, with what was saved since: what a next try is
   * compared with.
   */
  before: HouseholdList;
};

/**
 * Save a note's edit form. Only what differs from `before`, the list as editing
 * began, is sent, so what others changed meanwhile stays. No message holds a
 * whole note: the lines go one by one, then the name and the kind, each after
 * the answer to the one before, as the core reads and writes whole rows.
 */
export async function saveNote(
  bridge: Bridge,
  before: HouseholdList,
  edit: NoteEdit,
  /** The lines the list has now. */
  now: HouseholdList["lines"],
): Promise<NoteSaved> {
  const list_id = before.list_id;
  let held = before;
  const write = async (type: keyof Messages, body: unknown) => {
    try {
      const reply = await bridge.request(type, body as never);
      const answer = reply.body as DeviceListSaved;
      return reply.type === "device_copy.list_saved" && answer.saved
        ? answer
        : undefined;
    } catch {
      return undefined;
    }
  };
  /** Add a line. Gives it as the list now holds it, or nothing. */
  const add = async (text: string) => {
    const answer = await write("device_copy.list_item_add", {
      list_id,
      item_text: text,
    });
    return answer?.item_id
      ? {
          item_id: answer.item_id,
          item_text: text,
          ticked: false,
          added_at: Date.now(),
        }
      : undefined;
  };
  const line = async (change: LineChange): Promise<boolean> => {
    if (change.what === "add") {
      const added = await add(change.text);
      if (!added) return false;
      held = { ...held, lines: [...held.lines, added] };
      return true;
    }
    const item_id = change.itemId;
    // Someone else may have removed the line meanwhile.
    const gone = !now.some((entry) => entry.item_id === item_id);
    if (change.what === "edit" && gone) {
      // What was typed comes back as a new line, held where the old one was.
      const added = await add(change.text);
      if (!added) return false;
      const lines = held.lines.map((entry) =>
        entry.item_id === item_id ? added : entry,
      );
      held = { ...held, lines };
      return true;
    }
    if (change.what === "remove") {
      if (
        !gone &&
        !(await write("device_copy.list_item_remove", { list_id, item_id }))
      ) {
        return false;
      }
      const lines = held.lines.filter((entry) => entry.item_id !== item_id);
      held = { ...held, lines };
      return true;
    }
    const answer = await write("device_copy.list_item_change", {
      list_id,
      item_id,
      item_text: change.text,
    });
    if (!answer) return false;
    const lines = held.lines.map((entry) =>
      entry.item_id === item_id ? { ...entry, item_text: change.text } : entry,
    );
    held = { ...held, lines };
    return true;
  };

  for (const change of lineChanges(before.lines, edit.text)) {
    if (!(await line(change))) return { saved: false, before: held };
  }
  const name = edit.name.trim();
  if (name && name !== before.list_name) {
    const body = { list_id, list_name: name };
    if (!(await write("device_copy.list_rename", body))) {
      return { saved: false, before: held };
    }
    held = { ...held, list_name: name };
  }
  if (edit.kind !== before.list_kind) {
    const body = { list_id, list_kind: edit.kind };
    if (!(await write("device_copy.list_kind_change", body))) {
      return { saved: false, before: held };
    }
    held = { ...held, list_kind: edit.kind as HouseholdList["list_kind"] };
  }
  return { saved: true, before: held };
}
