import { useEffect, useMemo, useRef, useSyncExternalStore } from "react";
import { keepTyped, keptTyped, unsavedFields } from "../../typed/keptTyped";

/** What `useDraft` gives a page. `saved` and `draft` are undefined until the load is done. */
export type DraftState<T> = {
  /** What the server holds. */
  saved: T | undefined;
  /** What the admin is editing. */
  draft: T | undefined;
  setDraft: (next: T) => void;
  /** How many fields or list records differ from `saved`. */
  changeCount: number;
  /** True while the save waits for the server's acknowledgement. */
  saving: boolean;
  /** A sentence about what went wrong, or an empty string. */
  problem: string;
  /** A password was typed before the browser loaded the page again: it is asked for again. */
  secretLost: boolean;
  /** Resolves with true when the server stored the draft. */
  save: () => Promise<boolean>;
  /** `save`, after the save that already runs. True when stored and no change is left. */
  saveToLeave: () => Promise<boolean>;
  /** Resolves when no save runs any more, so `saved` is what the server holds. */
  saveSettled: () => Promise<void>;
  discard: () => void;
  /**
   * Applies a change that was already made on the server (an action that acts
   * at once) to both the saved value and the draft, so the save bar does not
   * count it and other unsaved edits stay. `saved` is the saved value before
   * the change, for what the draft has to take back from it.
   */
  applyToBoth: (change: (value: T, saved: T) => T) => void;
  /** Shows what went wrong with an action that acts at once, in the page banner. */
  showProblem: (error: unknown) => void;
  /** Takes the banner away: a new action that acts at once has started. */
  clearProblem: () => void;
};

/** The field that names a list record: the first one whose name ends in "Key". */
function recordKey(record: unknown, position: number): string {
  if (typeof record === "object" && record !== null) {
    for (const [field, value] of Object.entries(record)) {
      if (field.endsWith("Key")) return String(value);
    }
  }
  return `position-${position}`;
}

/**
 * The number of top-level fields that differ (one each), and for a list field
 * the number of records added, removed or changed, matched by their key.
 */
export function countChanges(saved: object, draft: object): number {
  const savedFields = saved as Record<string, unknown>;
  const draftFields = draft as Record<string, unknown>;
  const fields = new Set([
    ...Object.keys(savedFields),
    ...Object.keys(draftFields),
  ]);
  let count = 0;
  for (const field of fields) {
    const before = savedFields[field];
    const after = draftFields[field];
    if (Array.isArray(before) && Array.isArray(after)) {
      const beforeByKey = new Map(
        before.map((record, at) => [recordKey(record, at), record]),
      );
      const afterByKey = new Map(
        after.map((record, at) => [recordKey(record, at), record]),
      );
      for (const [key, record] of afterByKey) {
        const was = beforeByKey.get(key);
        if (was === undefined || JSON.stringify(was) !== JSON.stringify(record))
          count += 1;
      }
      for (const key of beforeByKey.keys()) {
        if (!afterByKey.has(key)) count += 1;
      }
    } else if (JSON.stringify(before) !== JSON.stringify(after)) {
      count += 1;
    }
  }
  return count;
}

/** The fields that are never kept for the tab: a password or a key is typed again. */
const SECRET_FIELDS = [
  "newAppPassword",
  "newOpenweatherKey",
  "newCartesiaAdminKey",
  "newClientSecret",
];

/**
 * For a page whose draft holds files, or household data that may not stay in
 * the browser: what to keep of it instead of the unsaved fields.
 */
export type KeptEdits<T, Kept> = {
  /** Undefined: nothing is edited. */
  editsOf: (saved: T, draft: T) => Kept | undefined;
  /** The edits put back on what the server holds now. */
  putBack: (loaded: T, kept: Kept) => T;
};

/**
 * What is kept of a draft: its unsaved fields, and whether a password was one.
 * `base`: what those fields were changed from, for a page that asks for it.
 */
type KeptDraft<T> = {
  fields: Partial<T>;
  secretTyped: boolean;
  base?: Partial<T>;
};

function keptPartOf<T extends object>(saved: T, draft: T): KeptDraft<T> {
  const fields: Record<string, unknown> = { ...unsavedFields(saved, draft) };
  const secretTyped = SECRET_FIELDS.some((field) => field in fields);
  for (const field of SECRET_FIELDS) delete fields[field];
  return { fields: fields as Partial<T>, secretTyped };
}

/**
 * A save that stored only a part of the draft. `stored` is what the server
 * holds now: it becomes the saved value, and the draft keeps the rest pending.
 */
export class PartialSaveError<T> extends Error {
  readonly stored: T;
  /** The draft with what was stored given its stored keys, when they differ. */
  readonly draft: T | undefined;
  constructor(message: string, stored: T, draft?: T) {
    super(message);
    this.stored = stored;
    this.draft = draft;
  }
}

/**
 * What was edited between `from` and `now`, put on `onto`: per field, and in a
 * list per record. A record that only `onto` has stays: someone else added it.
 */
function withEdits<T extends object>(from: T, now: T, onto: T): T {
  const same = (first: unknown, second: unknown) =>
    JSON.stringify(first) === JSON.stringify(second);
  const before = from as Record<string, unknown>;
  const result = structuredClone(onto) as Record<string, unknown>;
  for (const [field, value] of Object.entries(now)) {
    const was = before[field];
    const target = result[field];
    if (same(was, value)) continue;
    if (
      !Array.isArray(was) ||
      !Array.isArray(value) ||
      !Array.isArray(target)
    ) {
      result[field] = value;
      continue;
    }
    const byKey = (records: unknown[]) =>
      new Map(records.map((record, at) => [recordKey(record, at), record]));
    const old = byKey(was);
    const edited = byKey(value);
    const next = byKey(target);
    for (const [key, record] of edited) {
      if (!same(old.get(key), record)) next.set(key, record);
    }
    for (const key of old.keys()) {
      if (!edited.has(key)) next.delete(key);
    }
    result[field] = [...next.values()];
  }
  return result as T;
}

function wordsOf(error: unknown): string {
  return error instanceof Error ? error.message : "Could not save. Try again.";
}

/** The state of one draft, as the controller hands it out. */
export type DraftSnapshot<T> = Omit<
  DraftState<T>,
  | "setDraft"
  | "save"
  | "saveToLeave"
  | "saveSettled"
  | "discard"
  | "applyToBoth"
  | "showProblem"
  | "clearProblem"
>;

/**
 * The state transitions of a draft, without React: load once, edit a copy,
 * save the copy. `useDraft` is a thin wrapper around it.
 */
export function createDraftController<T extends object, Kept = never>(
  load: () => Promise<T>,
  /** Also given the saved value the draft was made from. */
  save: (draft: T, saved: T) => Promise<T>,
  /** The name under which the unsaved fields are kept for the tab. */
  formName?: string,
  /**
   * For a save that merges with what others stored: keep what the unsaved
   * fields were changed from too, put edits made during a save on what it
   * stored, and load again on Discard after a save that failed.
   */
  keepsBase = false,
  keptEdits?: KeptEdits<T, Kept>,
) {
  let snapshot: DraftSnapshot<T> = {
    saved: undefined,
    draft: undefined,
    changeCount: 0,
    saving: false,
    problem: "",
    secretLost: false,
  };
  const listeners = new Set<() => void>();
  // The page is gone: what a late save says is not kept any more.
  let closed = false;

  const set = (next: Partial<Omit<DraftSnapshot<T>, "changeCount">>): void => {
    const merged = { ...snapshot, ...next };
    snapshot = {
      ...merged,
      changeCount:
        merged.saved === undefined || merged.draft === undefined
          ? 0
          : countChanges(merged.saved, merged.draft),
    };
    const { saved, draft } = merged;
    const keeps = formName !== undefined && !closed;
    if (keeps && saved && draft && keptEdits) {
      keepTyped(formName, keptEdits.editsOf(saved, draft));
    } else if (keeps && saved && draft) {
      const kept = keptPartOf(saved, draft);
      // Typed again: it is not lost any more.
      if (kept.secretTyped) snapshot.secretLost = false;
      kept.secretTyped ||= snapshot.secretLost;
      if (keepsBase) {
        kept.base = Object.fromEntries(
          Object.entries(saved).filter(([field]) => field in kept.fields),
        ) as Partial<T>;
      }
      const nothing =
        !kept.secretTyped && Object.keys(kept.fields).length === 0;
      keepTyped(formName, nothing ? undefined : kept);
    }
    for (const listener of listeners) listener();
  };

  // What the server held when a kept draft was put back on its older base:
  // Discard goes to this.
  let newest: T | undefined;
  // The last save failed: the server may have stored it all the same.
  let uncertain = false;
  /** After Discard of an uncertain save: shows what the server really holds. */
  const loadAgain = async (shown: T) => {
    const lastSave = running;
    try {
      const loaded = await load();
      // A save that started meanwhile says itself what is stored.
      if (running !== lastSave) return;
      uncertain = false;
      set({
        saved: loaded,
        draft: withEdits(shown, snapshot.draft ?? shown, loaded),
      });
    } catch (error) {
      if (running === lastSave) set({ problem: wordsOf(error) });
    }
  };
  // The save that was started last.
  let running = Promise.resolve(false);
  // Goes up with each choice to save or drop on leaving: only the last counts.
  let leaving = 0;

  const controller = {
    getSnapshot: () => snapshot,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    /** The page closes: it has saved or dropped its draft. */
    close(): void {
      closed = true;
      if (formName !== undefined) keepTyped(formName, undefined);
    },
    async load(): Promise<void> {
      closed = false;
      try {
        const loaded = await load();
        // Edits the browser threw away with the page are put back.
        if (keptEdits && formName !== undefined && !closed) {
          const edits = keptTyped<Kept>(formName);
          const copy = structuredClone(loaded);
          set({
            saved: loaded,
            draft: edits === undefined ? copy : keptEdits.putBack(copy, edits),
          });
          return;
        }
        const kept =
          formName === undefined || closed
            ? undefined
            : keptTyped<KeptDraft<T>>(formName);
        newest = kept?.base === undefined ? undefined : loaded;
        set({
          saved: { ...loaded, ...kept?.base },
          draft: { ...structuredClone(loaded), ...kept?.fields },
          secretLost: kept?.secretTyped ?? false,
        });
      } catch (error) {
        set({ problem: wordsOf(error) });
      }
    },
    setDraft(next: T): void {
      set({ draft: next });
    },
    async save(): Promise<boolean> {
      const { draft: sent, saved: base, saving } = snapshot;
      if (sent === undefined || base === undefined || saving) return false;
      const sentSnapshot = JSON.stringify(sent);
      let settle: (stored: boolean) => void = () => {};
      running = new Promise((resolve) => {
        settle = resolve;
      });
      set({ saving: true, problem: "" });
      try {
        const stored = await save(sent, base);
        newest = undefined;
        uncertain = false;
        // An edit made while the save was pending stays in the draft.
        const untouched =
          snapshot.draft !== undefined &&
          JSON.stringify(snapshot.draft) === sentSnapshot;
        // What was stored may hold changes of another admin: a draft without
        // them would take them away with the next save.
        const touched =
          keepsBase && snapshot.draft !== undefined
            ? withEdits(sent, snapshot.draft, stored)
            : snapshot.draft;
        set({
          saved: stored,
          draft: untouched ? structuredClone(stored) : touched,
          saving: false,
          secretLost: false,
        });
        settle(true);
        return true;
      } catch (error) {
        const untouched =
          snapshot.draft !== undefined &&
          JSON.stringify(snapshot.draft) === sentSnapshot;
        uncertain = keepsBase;
        let partly: Partial<Pick<DraftSnapshot<T>, "saved" | "draft">> = {};
        if (error instanceof PartialSaveError) {
          newest = undefined;
          partly = { saved: error.stored as T };
          if (untouched && error.draft !== undefined) {
            partly.draft = error.draft as T;
          } else if (keepsBase && snapshot.draft !== undefined) {
            partly.draft = withEdits(
              sent,
              snapshot.draft,
              (error.draft ?? error.stored) as T,
            );
          }
        }
        set({
          ...partly,
          problem: wordsOf(error),
          saving: false,
        });
        settle(false);
        return false;
      }
    },
    async saveToLeave(): Promise<boolean> {
      leaving += 1;
      const mine = leaving;
      if (snapshot.saving) {
        if (!(await running)) return false;
        if (snapshot.changeCount === 0) return true;
        // Edits made during that save are left: save those too, unless the
        // admin chose something else meanwhile.
        if (mine !== leaving) return false;
      }
      return (await controller.save()) && snapshot.changeCount === 0;
    },
    async saveSettled(): Promise<void> {
      leaving += 1;
      if (snapshot.saving) await running;
    },
    discard(): void {
      leaving += 1;
      const held = newest ?? snapshot.saved;
      if (held !== undefined) {
        newest = undefined;
        set({
          saved: held,
          draft: structuredClone(held),
          problem: "",
          secretLost: false,
        });
        if (uncertain && !snapshot.saving) void loadAgain(held);
      } else {
        set({ problem: "" });
      }
    },
    applyToBoth(change: (value: T, saved: T) => T): void {
      const { saved, draft } = snapshot;
      if (saved === undefined || draft === undefined) return;
      set({
        saved: change(structuredClone(saved), saved),
        draft: change(structuredClone(draft), saved),
      });
    },
    showProblem(error: unknown): void {
      set({ problem: wordsOf(error) });
    },
    clearProblem(): void {
      set({ problem: "" });
    },
  };
  return controller;
}

/**
 * Loads a value, lets a page edit a copy of it, and saves the copy. The save
 * resolves when the server has stored it; the stored value then becomes the
 * saved one. A new `reloadKey` drops the draft and loads again: guard that
 * with `useLeaveGuard` when there are changes.
 *
 * With a `formName`, such as `features/routing/`, the unsaved fields are kept
 * for the tab, so they are there when a phone's browser loads the page again.
 * The `reloadKey` is added to it: `keptFormAfter` gives it back, to open the
 * same person or mailbox again. A page whose draft holds files, or large parts of
 * the household's data, says with `keptEdits` what is kept of it: a constant
 * outside the page. A page whose save merges its changes with
 * those of another admin sets `keepsBase`: after a reload it still knows which
 * of the differences are its own.
 */
export function useDraft<T extends object, Kept = never>(
  load: () => Promise<T>,
  save: (draft: T, saved: T) => Promise<T>,
  reloadKey = "",
  formName?: string,
  keepsBase = false,
  keptEdits?: KeptEdits<T, Kept>,
): DraftState<T> {
  // The functions of the page are new on every render: the latest are kept here.
  const latest = useRef({ load, save });
  latest.current = { load, save };
  const controller = useMemo(
    () =>
      createDraftController<T, Kept>(
        () => latest.current.load(),
        (draft, saved) => latest.current.save(draft, saved),
        formName === undefined ? undefined : formName + reloadKey,
        keepsBase,
        keptEdits,
      ),
    [reloadKey, formName, keepsBase, keptEdits],
  );
  useEffect(() => {
    void controller.load();
    return () => controller.close();
  }, [controller]);
  const snapshot = useSyncExternalStore(
    controller.subscribe,
    controller.getSnapshot,
  );
  return {
    ...snapshot,
    setDraft: controller.setDraft,
    save: controller.save,
    saveToLeave: controller.saveToLeave,
    saveSettled: controller.saveSettled,
    discard: controller.discard,
    applyToBoth: controller.applyToBoth,
    showProblem: controller.showProblem,
    clearProblem: controller.clearProblem,
  };
}
