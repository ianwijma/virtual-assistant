import { useCallback, useEffect, useRef, useState } from "react";
import type {
  AssistantWindowApi,
  AssistantWindowSettings,
} from "./assistantWindowSettings";

/** The choices as they are kept, undefined while not known, and a way to read them again. */
function useKept(api: AssistantWindowApi | undefined) {
  const [kept, setKept] = useState<AssistantWindowSettings>();
  // Counts what was told: a read that began before it is older.
  const told = useRef(0);
  const readAgain = useCallback(() => {
    if (!api) return;
    const before = told.current;
    api
      .read()
      .then((next) => told.current === before && setKept(next))
      .catch(() => {});
  }, [api]);
  useEffect(() => {
    if (!api) return;
    // Subscribe first, then read: a change that came meanwhile is newer.
    const stop = api.onChange((next) => {
      told.current += 1;
      setKept(next);
    }, readAgain);
    return () => {
      told.current += 1;
      stop();
    };
  }, [api, readAgain]);
  return { kept, readAgain };
}

/** The choices as they are kept. Undefined while not known. */
export const useKeptWindowSettings = (api: AssistantWindowApi | undefined) =>
  useKept(api).kept;

export type AssistantWindowDraft = ReturnType<typeof useAssistantWindowDraft>;

/**
 * The kept choices, the draft over them, and save and discard. `active`: the
 * settings are on the screen.
 */
export function useAssistantWindowDraft(
  api: AssistantWindowApi | undefined,
  active = true,
) {
  const { kept, readAgain } = useKept(api);
  // The desktop has a switch of its own for the start at login, and tells
  // nobody of a change: it is read when a person comes back here.
  useEffect(() => {
    if (!active) return;
    readAgain();
    window.addEventListener("focus", readAgain);
    return () => window.removeEventListener("focus", readAgain);
  }, [active, readAgain]);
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
        await api.save(
          { ...kept, ...changes },
          changed("startsAtLogin") ? changes.startsAtLogin : undefined,
        );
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
