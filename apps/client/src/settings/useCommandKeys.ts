import { useCallback, useEffect, useRef, useState } from "react";
import {
  type CommandKeysApi,
  type CommandKeysStatus,
  type KeyChanges,
  normaliseKeys,
  shownKeys,
} from "./commandKeys";

/** The keys of the commands as they are kept. Null while not known. */
export function useCommandKeysStatus(
  api: CommandKeysApi | undefined,
): CommandKeysStatus | null {
  const [status, setStatus] = useState<CommandKeysStatus | null>(null);
  useEffect(() => {
    if (!api) return;
    let current = true;
    // Subscribe first, then read: an event that came meanwhile is newer.
    let eventSeen = false;
    const stop = api.onStatus(
      (next) => {
        eventSeen = true;
        setStatus(next);
      },
      () => {
        api
          .read()
          .then((next) => current && !eventSeen && setStatus(next))
          .catch(() => {});
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  return status;
}

export type CommandKeysState = ReturnType<typeof useCommandKeys>;

/** The saved keys, the draft over them, and save and discard. */
export function useCommandKeys(api: CommandKeysApi | undefined) {
  const saved = useCommandKeysStatus(api);
  const [kept, setDraft] = useState<KeyChanges>({});
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const running = useRef(false);
  // What was saved meanwhile is no change any more.
  const draft = saved ? normaliseKeys(kept, saved) : {};

  const send = useCallback(
    async (changes: KeyChanges): Promise<boolean> => {
      if (!api || running.current) return false;
      running.current = true;
      setSaving(true);
      setError(null);
      let ok = true;
      try {
        await api.setKeys(changes);
      } catch (failure) {
        ok = false;
        setError(String(failure instanceof Error ? failure.message : failure));
      }
      running.current = false;
      setSaving(false);
      return ok;
    },
    [api],
  );

  return {
    saved,
    draft,
    shown: saved ? shownKeys(saved, draft) : null,
    changeCount: Object.keys(draft).length,
    saving,
    error,
    change: (next: KeyChanges) =>
      setDraft((before) => ({ ...before, ...next })),
    save: async () => {
      const ok = await send(draft);
      if (ok) setDraft({});
      return ok;
    },
    discard: () => {
      setDraft({});
      setError(null);
    },
    /** Register the keys that are kept again. */
    tryAgain: () => send({}),
  };
}
