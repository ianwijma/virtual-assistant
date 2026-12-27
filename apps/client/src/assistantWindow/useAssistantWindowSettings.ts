import { useEffect, useState } from "react";
import type {
  AssistantWindowApi,
  AssistantWindowSettings,
} from "./assistantWindow";

/** The choices as they are kept. Undefined while not known. */
export function useKeptWindowSettings(
  api: AssistantWindowApi | undefined,
): AssistantWindowSettings | undefined {
  const [kept, setKept] = useState<AssistantWindowSettings>();
  useEffect(() => {
    if (!api) return;
    let current = true;
    // Subscribe first, then read: a change that came meanwhile is newer.
    let changeSeen = false;
    const stop = api.onChange(
      (next) => {
        changeSeen = true;
        setKept(next);
      },
      () => {
        api
          .read()
          .then((next) => current && !changeSeen && setKept(next))
          .catch(() => {});
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  return kept;
}

export type AssistantWindowDraft = ReturnType<typeof useAssistantWindowDraft>;

/** The kept choices, the draft over them, and save and discard. */
export function useAssistantWindowDraft(api: AssistantWindowApi | undefined) {
  const kept = useKeptWindowSettings(api);
  const [changes, setChanges] = useState<Partial<AssistantWindowSettings>>({});
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const changed = (key: keyof AssistantWindowSettings) =>
    kept !== undefined && key in changes && changes[key] !== kept[key];
  const keys = Object.keys(changes) as (keyof AssistantWindowSettings)[];
  return {
    shown: kept ? { ...kept, ...changes } : undefined,
    changed,
    changeCount: keys.filter(changed).length,
    saving,
    failed,
    change: (next: Partial<AssistantWindowSettings>) =>
      setChanges((before) => ({ ...before, ...next })),
    save: async () => {
      if (!api || !kept || saving) return false;
      setSaving(true);
      setFailed(false);
      try {
        await api.save({ ...kept, ...changes });
        setChanges({});
        return true;
      } catch {
        setFailed(true);
        return false;
      } finally {
        setSaving(false);
      }
    },
    discard: () => {
      setChanges({});
      setFailed(false);
    },
  };
}
