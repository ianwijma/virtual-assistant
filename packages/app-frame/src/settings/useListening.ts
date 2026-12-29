import { useCallback, useEffect, useRef, useState } from "react";
import type { ListeningApi, ListeningStatus } from "./listening";
import {
  type ListeningDraft,
  listeningChangeCount,
  normalise,
  saveListening,
  shownListening,
} from "./listeningDraft";

/** The saved listening status, the draft over it, and save and discard. */
export function useListening(
  api: ListeningApi,
  initialDraft: ListeningDraft = {},
) {
  const [saved, setSaved] = useState<ListeningStatus | null>(null);
  const [draft, setDraft] = useState<ListeningDraft>(initialDraft);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const running = useRef(false);

  useEffect(() => {
    let current = true;
    // Subscribe first, then read; a status event that came in meanwhile is
    // newer than the read and wins.
    let eventSeen = false;
    const stop = api.onStatus(
      (status) => {
        eventSeen = true;
        setSaved(status);
      },
      () => {
        api
          .read()
          .then((status) => current && !eventSeen && setSaved(status))
          .catch(() => {});
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);

  const reread = useCallback(async () => {
    const status = await api.read();
    setSaved(status);
    setDraft((before) => normalise(before, status));
  }, [api]);

  const save = useCallback(async (): Promise<boolean> => {
    if (running.current) return false;
    running.current = true;
    setSaving(true);
    setError(null);
    let ok = true;
    try {
      await saveListening(api, draft);
    } catch (failure) {
      ok = false;
      setError(String(failure instanceof Error ? failure.message : failure));
    }
    try {
      await reread();
    } catch {
      // The status event brings the saved status.
    }
    running.current = false;
    setSaving(false);
    return ok;
  }, [api, draft, reread]);

  // Runs one at a time with Save, and registers the keys the desktop has
  // kept now, not the page's copy, so a key removed by a Save meanwhile is
  // never put back.
  const tryAgain = useCallback(async () => {
    if (running.current) return;
    running.current = true;
    setSaving(true);
    setError(null);
    try {
      const current = await api.read();
      await api.setKeys(current.pushToTalkKeys);
      await reread();
    } catch (failure) {
      setError(String(failure instanceof Error ? failure.message : failure));
    }
    running.current = false;
    setSaving(false);
  }, [api, reread]);

  const change = useCallback(
    (next: ListeningDraft) =>
      setDraft((before) =>
        saved ? normalise({ ...before, ...next }, saved) : before,
      ),
    [saved],
  );

  const discard = useCallback(() => {
    setDraft({});
    setError(null);
  }, []);

  return {
    saved,
    draft,
    shown: saved ? shownListening(saved, draft) : null,
    changeCount: listeningChangeCount(draft),
    saving,
    error,
    change,
    save,
    discard,
    tryAgain,
    /** At once, without Save: the status event shows it. */
    unmute: () => {
      api
        .setMuted(false)
        .catch((failure) =>
          setError(
            String(failure instanceof Error ? failure.message : failure),
          ),
        );
    },
  };
}
