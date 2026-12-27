import type {
  Bridge,
  DeviceListSaved,
  HouseholdList,
  Messages,
} from "@heem/bridge";
import { SAVE_WAIT_MS } from "../saving/useFormSave";
import type { DraftItem } from "./noteDraft";

/** What the core says of one write, or nothing when it says no or does not answer. */
async function writeToCopy(
  bridge: Bridge,
  type: keyof Messages,
  body: unknown,
): Promise<DeviceListSaved | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<undefined>((resolve) => {
    timer = setTimeout(() => resolve(undefined), SAVE_WAIT_MS);
  });
  try {
    const reply = await Promise.race([
      bridge.request(type, body as never),
      late,
    ]);
    const answer = reply?.body as DeviceListSaved | undefined;
    return reply?.type === "device_copy.list_saved" && answer?.saved
      ? answer
      : undefined;
  } catch {
    return undefined;
  } finally {
    clearTimeout(timer);
  }
}

/** What a note's edit form holds when Save is pressed. */
export type NoteEdit = { name: string; kind: string; items: DraftItem[] };

export type NoteSaved = {
  /** Every change was saved. */
  saved: boolean;
  /**
   * The list as editing began, with what was saved since: what a next try is
   * compared with.
   */
  before: HouseholdList;
  /** The lines of the form, each saved one with the id the list gave it. */
  items: DraftItem[];
};

/**
 * Save the edit form of a note that was deleted meanwhile: its words become a
 * new note, private when the old one was. A next try goes on with that one.
 */
export async function saveAsNew(
  bridge: Bridge,
  gone: HouseholdList,
  edit: NoteEdit,
): Promise<NoteSaved> {
  const list_name = edit.name.trim();
  const items = edit.items.map((item) => ({ ...item, itemId: undefined }));
  const answer = await writeToCopy(bridge, "device_copy.list_create", {
    list_name,
    list_kind: edit.kind,
    private: gone.owner !== undefined,
  });
  if (!answer) return { saved: false, before: gone, items };
  const made: HouseholdList = {
    ...gone,
    list_id: answer.list_id,
    list_name,
    list_kind: edit.kind as HouseholdList["list_kind"],
    lines: [],
  };
  return saveNote(bridge, made, { ...edit, items }, []);
}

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
  const tickNow = (itemId: string) =>
    now.find((line) => line.item_id === itemId)?.ticked;
  // A tick nobody touched here is as it is in the list now, also when its words
  // stand on another line. Settled before the first write changes a line.
  let items = edit.items.map((item): DraftItem => {
    const { tickOf } = item;
    if (!tickOf || tickOf.ticked !== item.ticked)
      return { ...item, tickOf: undefined };
    const ticked = tickNow(tickOf.itemId) ?? item.ticked;
    const own = tickOf.itemId === item.itemId;
    return { ...item, ticked, tickOf: own ? { ...tickOf, ticked } : undefined };
  });
  const stopped = () => ({ saved: false, before: held, items });
  const write = (type: keyof Messages, body: unknown) =>
    writeToCopy(bridge, type, body);
  const holdLine = (
    itemId: string,
    changed: Partial<HouseholdList["lines"][number]>,
  ) => {
    const lines = held.lines.map((line) =>
      line.item_id === itemId ? { ...line, ...changed } : line,
    );
    held = { ...held, lines };
  };
  const tick = async (item_id: string): Promise<boolean> => {
    const body = { list_id, item_id, ticked: true };
    if (!(await write("device_copy.list_item_change", body))) return false;
    holdLine(item_id, { ticked: true });
    return true;
  };
  /** Add a line, held at the end or in the place of a line that is gone. */
  const add = async (item: DraftItem, inPlaceOf?: string): Promise<boolean> => {
    const answer = await write("device_copy.list_item_add", {
      list_id,
      item_text: item.text,
    });
    const item_id = answer?.item_id;
    if (!item_id) return false;
    items = items.map((entry) =>
      entry.key === item.key ? { ...entry, itemId: item_id } : entry,
    );
    const added = {
      item_id,
      item_text: item.text,
      ticked: false,
      added_at: Date.now(),
    };
    if (inPlaceOf) holdLine(inPlaceOf, added);
    else held = { ...held, lines: [...held.lines, added] };
    return !item.ticked || tick(item_id);
  };

  for (const line of before.lines) {
    const { item_id } = line;
    // Someone else may have removed the line meanwhile.
    const gone = !now.some((entry) => entry.item_id === item_id);
    const item = items.find((entry) => entry.itemId === item_id);
    if (!item) {
      if (
        !gone &&
        !(await write("device_copy.list_item_remove", { list_id, item_id }))
      ) {
        return stopped();
      }
      const lines = held.lines.filter((entry) => entry.item_id !== item_id);
      held = { ...held, lines };
      continue;
    }
    const reworded = item.text !== line.item_text;
    if (gone) {
      // What was typed comes back as a new line. A tick alone does not.
      if (reworded && !(await add(item, item_id))) return stopped();
      continue;
    }
    const changed = {
      ...(reworded ? { item_text: item.text } : {}),
      ...(item.ticked !== tickNow(item_id) ? { ticked: item.ticked } : {}),
    };
    if (Object.keys(changed).length === 0) continue;
    const body = { list_id, item_id, ...changed };
    if (!(await write("device_copy.list_item_change", body))) return stopped();
    holdLine(item_id, changed);
  }
  for (const item of items.filter((entry) => !entry.itemId)) {
    if (!(await add(item))) return stopped();
  }

  const name = edit.name.trim();
  if (name && name !== before.list_name) {
    const body = { list_id, list_name: name };
    if (!(await write("device_copy.list_rename", body))) return stopped();
    held = { ...held, list_name: name };
  }
  if (edit.kind !== before.list_kind) {
    const body = { list_id, list_kind: edit.kind };
    if (!(await write("device_copy.list_kind_change", body))) return stopped();
    held = { ...held, list_kind: edit.kind as HouseholdList["list_kind"] };
  }
  return { saved: true, before: held, items };
}
