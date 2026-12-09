import { useCallback, useEffect, useRef, useState } from "react";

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
  save: () => void;
  discard: () => void;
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

function wordsOf(error: unknown): string {
  return error instanceof Error ? error.message : "Could not save. Try again.";
}

/**
 * Loads a value once, lets a page edit a copy of it, and saves the copy. The
 * save resolves when the server has stored it; the stored value then becomes
 * the saved one.
 */
export function useDraft<T extends object>(
  load: () => Promise<T>,
  save: (draft: T) => Promise<T>,
): DraftState<T> {
  const [saved, setSaved] = useState<T>();
  const [draft, setDraft] = useState<T>();
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  // The functions of the page are new on every render: the latest are kept here.
  const latest = useRef({ load, save });
  latest.current = { load, save };

  useEffect(() => {
    let current = true;
    latest.current.load().then(
      (loaded) => {
        if (!current) return;
        setSaved(loaded);
        setDraft(structuredClone(loaded));
      },
      (error: unknown) => {
        if (current) setProblem(wordsOf(error));
      },
    );
    return () => {
      current = false;
    };
  }, []);

  const saveDraft = useCallback(() => {
    if (draft === undefined) return;
    setSaving(true);
    setProblem("");
    latest.current.save(draft).then(
      (stored) => {
        setSaved(stored);
        setDraft(structuredClone(stored));
        setSaving(false);
      },
      (error: unknown) => {
        setProblem(wordsOf(error));
        setSaving(false);
      },
    );
  }, [draft]);

  const discard = useCallback(() => {
    if (saved !== undefined) setDraft(structuredClone(saved));
    setProblem("");
  }, [saved]);

  const changeCount =
    saved === undefined || draft === undefined ? 0 : countChanges(saved, draft);

  return {
    saved,
    draft,
    setDraft,
    changeCount,
    saving,
    problem,
    save: saveDraft,
    discard,
  };
}
