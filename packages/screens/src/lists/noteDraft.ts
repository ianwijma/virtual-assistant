import type { HouseholdList } from "@heem/bridge";
import { lineChanges } from "./noteChanges";

/** One line of a note's edit form, with its tick. */
export type DraftItem = {
  /** Stays the same while the form is open. */
  key: string;
  /** The line of the list it stands for. Left out: it is new. */
  itemId?: string;
  text: string;
  ticked: boolean;
};

/** A note's edit form while it is open. */
export type NoteDraft = {
  /** The list as editing began, with what was saved since. */
  before: HouseholdList;
  name: string;
  kind: string;
  /** The lines. As a note, `text` is ahead of them until it is read. */
  items: DraftItem[];
  /** The words of the field Text, for a note. */
  text: string;
  /** The words in the row "Add an item", for a checklist. */
  adding: string;
};

let lastKey = 0;
function newItem(text: string): DraftItem {
  lastKey += 1;
  return { key: `new-${lastKey}`, text, ticked: false };
}

function textOf(items: readonly DraftItem[]): string {
  return items.map((item) => item.text).join("\n");
}

export function draftOf(list: HouseholdList): NoteDraft {
  const items = list.lines.map((line) => ({
    key: line.item_id,
    itemId: line.item_id,
    text: line.item_text,
    ticked: line.ticked,
  }));
  return {
    before: list,
    name: list.list_name,
    kind: list.list_kind,
    items,
    text: textOf(items),
    adding: "",
  };
}

/** The lines after the text was edited: each one that stays keeps its tick. */
function itemsOfText(items: readonly DraftItem[], text: string): DraftItem[] {
  let kept = [...items];
  const lines = items.map((item) => ({
    item_id: item.key,
    item_text: item.text,
  }));
  for (const change of lineChanges(lines, text)) {
    if (change.what === "add") kept.push(newItem(change.text));
    else if (change.what === "remove")
      kept = kept.filter((item) => item.key !== change.itemId);
    else
      kept = kept.map((item) =>
        item.key === change.itemId ? { ...item, text: change.text } : item,
      );
  }
  return kept;
}

export function withAdded(draft: NoteDraft, texts: string[]): NoteDraft {
  return {
    ...draft,
    items: [...draft.items, ...texts.map(newItem)],
    adding: "",
  };
}

/** What the form holds now, as lines without empty ones. */
export function settledItems(draft: NoteDraft): DraftItem[] {
  if (draft.kind === "note") return itemsOfText(draft.items, draft.text);
  const adding = draft.adding.trim();
  const { items } = adding ? withAdded(draft, [adding]) : draft;
  return items
    .map((item) => ({ ...item, text: item.text.trim() }))
    .filter((item) => item.text !== "");
}

/** The same lines as a note or as a checklist. */
export function inKind(draft: NoteDraft, kind: string): NoteDraft {
  if (kind === draft.kind) return draft;
  const items = settledItems(draft);
  return { ...draft, kind, items, text: textOf(items), adding: "" };
}
