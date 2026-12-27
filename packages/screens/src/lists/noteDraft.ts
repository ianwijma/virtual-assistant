import type { HouseholdList } from "@heem/bridge";
import { changedNames } from "@heem/ui";
import { lineChanges } from "./noteChanges";

/** One line of a note's edit form, with its tick. */
export type DraftItem = {
  /** Stays the same while the form is open. */
  key: string;
  /** The line of the list it stands for. Left out: it is new. */
  itemId?: string;
  text: string;
  ticked: boolean;
  /**
   * The line of the list the tick came from, and the tick it had. Its words may
   * stand on another line now. Left out: the tick was made here.
   */
  tickOf?: { itemId: string; ticked: boolean };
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
    tickOf: { itemId: line.item_id, ticked: line.ticked },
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

/**
 * The lines after the text was edited. A list adds lines only at its end, so
 * one put in between moves the words on to the next lines. The ticks go with
 * the words: first to the lines with the same words, then to the line that
 * shares the most words, and last to the line in the same place.
 */
function itemsOfText(items: readonly DraftItem[], text: string): DraftItem[] {
  let lines = [...items];
  const before = items.map((item) => ({
    item_id: item.key,
    item_text: item.text,
  }));
  for (const change of lineChanges(before, text)) {
    if (change.what === "add") lines.push(newItem(change.text));
    else if (change.what === "remove")
      lines = lines.filter((item) => item.key !== change.itemId);
    else
      lines = lines.map((item) =>
        item.key === change.itemId ? { ...item, text: change.text } : item,
      );
  }
  // The lines from before whose tick no line has yet.
  const free = new Map(items.map((item) => [item.key, item]));
  const ticks = new Map<string, DraftItem>();
  const give = (line: DraftItem, from: DraftItem | undefined) => {
    if (!from || ticks.has(line.key) || !free.has(from.key)) return;
    free.delete(from.key);
    ticks.set(line.key, from);
  };
  // Two lines can have the same words: each takes the one in its own place.
  for (const line of lines) {
    const own = free.get(line.key);
    if (own?.text === line.text) give(line, own);
  }
  for (const line of lines) {
    give(
      line,
      [...free.values()].find((item) => item.text === line.text),
    );
  }
  const reworded = lines
    .filter((line) => !ticks.has(line.key))
    .flatMap((line) =>
      [...free.values()].map((from) => ({
        line,
        from,
        shared: sharedWords(line.text, from.text),
      })),
    )
    .filter(({ shared }) => shared > 0)
    .sort((one, other) => other.shared - one.shared);
  for (const { line, from } of reworded) give(line, from);
  for (const line of lines) give(line, free.get(line.key));
  return lines.map((line) => {
    const from = ticks.get(line.key);
    return { ...line, ticked: from?.ticked ?? false, tickOf: from?.tickOf };
  });
}

/** How many words two lines share, whatever their order and capitals. */
function sharedWords(one: string, other: string): number {
  const wordsOf = (text: string) =>
    new Set(text.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? []);
  const others = wordsOf(other);
  return [...wordsOf(one)].filter((word) => others.has(word)).length;
}

export function withAdded(draft: NoteDraft, texts: string[]): NoteDraft {
  return { ...draft, items: [...draft.items, ...texts.map(newItem)] };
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

/** The names of the fields that hold something else than the list did. */
export function unsavedNames(draft: NoteDraft): string[] {
  const linesOf = (of: NoteDraft) =>
    settledItems(of).map(({ text, ticked }) => [text, ticked]);
  const lines = draft.kind === "note" ? "Text" : "Items";
  return changedNames(
    {
      Title: draft.before.list_name,
      Kind: draft.before.list_kind,
      [lines]: linesOf(draftOf(draft.before)),
    },
    { Title: draft.name, Kind: draft.kind, [lines]: linesOf(draft) },
  );
}

/** The same lines as a note or as a checklist. */
export function inKind(draft: NoteDraft, kind: string): NoteDraft {
  if (kind === draft.kind) return draft;
  const items = settledItems(draft);
  return { ...draft, kind, items, text: textOf(items), adding: "" };
}
