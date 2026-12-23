import type { ReactNode } from "react";
import { type MenuMoveKey, nextMenuIndex } from "../menu/menu";

/** Points at one entry: the provider it belongs to and its id there. */
export type SelectorEntryKey = { providerId: string; entryId: string };

/** A download an entry offers, or one that is under way. */
export type SelectorDownload =
  | { state: "available"; size: string }
  | { state: "downloading"; percent: number };

/** One entry of a provider, such as a voice or a model. */
export type SelectorEntry = {
  id: string;
  name: string;
  /** The second line, such as the language and the size. */
  description?: string;
  /** Left out when the entry is ready to use. */
  download?: SelectorDownload;
};

/**
 * A provider's entries, which the host may load only when they are needed.
 * Left out, they have not been asked for yet.
 */
export type SelectorEntryList =
  | { state: "loading" }
  | { state: "failed"; message: string }
  | { state: "loaded"; entries: readonly SelectorEntry[] };

/** A provider that cannot be used now, with why, and what to do about it. */
export type SelectorProviderBlock = {
  reason: string;
  actionLabel?: string;
  onAction?: () => void;
};

/** One provider and its entries. */
export type SelectorProvider = {
  id: string;
  name: string;
  /** An icon, shown in a small accent square. */
  mark: ReactNode;
  /** The second line of its row, such as "Runs on this server". */
  description?: string;
  entryList?: SelectorEntryList;
  /** The count to show before the entries are loaded. */
  entryCount?: number;
  /** Set when the provider cannot be used: its row shows why and does not open. */
  blocked?: SelectorProviderBlock;
};

/** What the popup shows: the providers, the favourites or one provider. */
export type SelectorView =
  | { kind: "providers" }
  | { kind: "favourites" }
  | { kind: "provider"; providerId: string };

export type SelectorState = {
  open: boolean;
  view: SelectorView;
  query: string;
};

export const closedSelector: SelectorState = {
  open: false,
  view: { kind: "providers" },
  query: "",
};

/** What a person does in the selector. */
export type SelectorEvent =
  | { kind: "open" }
  | { kind: "close" }
  | { kind: "show"; view: SelectorView }
  | { kind: "back" }
  | { kind: "search"; query: string }
  | { kind: "choose"; entry: SelectorEntryKey }
  | { kind: "choose-by-name"; entry: SelectorEntryKey }
  | { kind: "favourite"; entry: SelectorEntryKey; favourite: boolean }
  | { kind: "preview-start"; entry: SelectorEntryKey }
  | { kind: "preview-stop"; entry: SelectorEntryKey }
  | { kind: "download-start"; entry: SelectorEntryKey }
  | { kind: "download-cancel"; entry: SelectorEntryKey };

/** The callbacks of the host. A control whose callback is missing is not drawn. */
export type SelectorCallbacks = {
  onChoose: (entry: SelectorEntryKey) => void;
  onChooseByName?: (entry: SelectorEntryKey) => void;
  onFavouriteToggle?: (entry: SelectorEntryKey, favourite: boolean) => void;
  onPreviewStart?: (entry: SelectorEntryKey) => void;
  onPreviewStop?: (entry: SelectorEntryKey) => void;
  onDownloadStart?: (entry: SelectorEntryKey) => void;
  onDownloadCancel?: (entry: SelectorEntryKey) => void;
};

/**
 * The next state after an event, and the host's callback it calls. Choosing
 * closes the popup; a preview, a star or a download leaves it as it is.
 */
export function selectorStep(
  state: SelectorState,
  event: SelectorEvent,
  callbacks: SelectorCallbacks,
): SelectorState {
  switch (event.kind) {
    case "open":
      return { ...closedSelector, open: true };
    case "close":
      return { ...state, open: false };
    case "show":
      return { ...state, view: event.view };
    case "back":
      return { ...state, view: { kind: "providers" } };
    case "search":
      return { ...state, query: event.query };
    case "choose":
      callbacks.onChoose(event.entry);
      return { ...state, open: false };
    case "choose-by-name":
      callbacks.onChooseByName?.(event.entry);
      return { ...state, open: false };
    case "favourite":
      callbacks.onFavouriteToggle?.(event.entry, event.favourite);
      return state;
    case "preview-start":
      callbacks.onPreviewStart?.(event.entry);
      return state;
    case "preview-stop":
      callbacks.onPreviewStop?.(event.entry);
      return state;
    case "download-start":
      callbacks.onDownloadStart?.(event.entry);
      return state;
    case "download-cancel":
      callbacks.onDownloadCancel?.(event.entry);
      return state;
  }
}

export function sameEntry(
  one: SelectorEntryKey | undefined,
  other: SelectorEntryKey | undefined,
) {
  return (
    one !== undefined &&
    other !== undefined &&
    one.providerId === other.providerId &&
    one.entryId === other.entryId
  );
}

/** The loaded entries of a provider; none while they load or failed. */
export function loadedEntries(provider: SelectorProvider) {
  return provider.entryList?.state === "loaded"
    ? provider.entryList.entries
    : [];
}

/** The entry a key points at, if it is loaded. */
export function findEntry(
  providers: readonly SelectorProvider[],
  key: SelectorEntryKey | undefined,
) {
  if (!key) return undefined;
  const provider = providers.find((one) => one.id === key.providerId);
  const entry = provider
    ? loadedEntries(provider).find((one) => one.id === key.entryId)
    : undefined;
  return { provider, entry };
}

/** The entries of one provider, shown together under its name. */
export type SelectorGroup = {
  provider: SelectorProvider;
  entries: readonly SelectorEntry[];
};

/**
 * The entries of every usable provider whose name or second line holds the
 * query, ignoring capitals, grouped by provider in the providers' order.
 */
export function searchEntries(
  providers: readonly SelectorProvider[],
  query: string,
): SelectorGroup[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [];
  const groups: SelectorGroup[] = [];
  for (const provider of providers) {
    if (provider.blocked) continue;
    const entries = loadedEntries(provider).filter(
      (entry) =>
        entry.name.toLowerCase().includes(needle) ||
        (entry.description ?? "").toLowerCase().includes(needle),
    );
    if (entries.length > 0) groups.push({ provider, entries });
  }
  return groups;
}

/** The favourite entries that are loaded, grouped by provider. */
export function favouriteGroups(
  providers: readonly SelectorProvider[],
  favourites: readonly SelectorEntryKey[],
): SelectorGroup[] {
  const groups: SelectorGroup[] = [];
  for (const provider of providers) {
    const entries = loadedEntries(provider).filter((entry) =>
      favourites.some((key) =>
        sameEntry(key, { providerId: provider.id, entryId: entry.id }),
      ),
    );
    if (entries.length > 0) groups.push({ provider, entries });
  }
  return groups;
}

/** The count a provider's row shows: its entries, or the count it was given. */
export function providerCount(provider: SelectorProvider) {
  return provider.entryList?.state === "loaded"
    ? provider.entryList.entries.length
    : provider.entryCount;
}

/** The controls one row of entries draws, each in its own fixed slot. */
export type SelectorRowControls = {
  /** First slot: a download button, or the percentage of a download. */
  download: "button" | "percent" | null;
  /** Second slot: play, stop, or cancel while downloading. */
  play: "play" | "stop" | "cancel" | null;
  /** Third slot: the star. */
  star: boolean;
};

/** Which controls a row draws, from its entry and the callbacks the host gave. */
export function rowControls(
  entry: SelectorEntry,
  playing: boolean,
  callbacks: SelectorCallbacks,
): SelectorRowControls {
  const downloading = entry.download?.state === "downloading";
  const canDownload =
    entry.download?.state === "available" && Boolean(callbacks.onDownloadStart);
  let play: SelectorRowControls["play"] = null;
  if (downloading) play = callbacks.onDownloadCancel ? "cancel" : null;
  // An entry that is still to be downloaded has nothing to play.
  else if (entry.download) play = null;
  else if (playing && callbacks.onPreviewStop) play = "stop";
  else if (callbacks.onPreviewStart) play = "play";
  return {
    download: downloading ? "percent" : canDownload ? "button" : null,
    play,
    star: Boolean(callbacks.onFavouriteToggle),
  };
}

/** The slots a list reserves: one is kept only when a row in it uses it. */
export type SelectorSlots = {
  download: boolean;
  play: boolean;
  star: boolean;
};

export function listSlots(rows: readonly SelectorRowControls[]): SelectorSlots {
  return {
    download: rows.some((row) => row.download !== null),
    play: rows.some((row) => row.play !== null),
    star: rows.some((row) => row.star),
  };
}

/** What a key does on the rows: move the focus to a row, or none. */
export function rowKeyTarget(
  rowCount: number,
  from: number,
  key: string,
): number | null {
  if (rowCount === 0) return null;
  if (
    key !== "ArrowDown" &&
    key !== "ArrowUp" &&
    key !== "Home" &&
    key !== "End"
  )
    return null;
  const all = Array.from({ length: rowCount }, () => false);
  return nextMenuIndex(all, from, key as MenuMoveKey);
}

/** "1 voice", "3 voices". */
export function countWords(
  count: number,
  noun: { one: string; other: string },
) {
  return `${count} ${count === 1 ? noun.one : noun.other}`;
}
