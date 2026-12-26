import { useCallback, useEffect, useRef, useState } from "react";
import {
  applyOutcome,
  buildChanges,
  changeCount,
  changeSetting,
  discardDraft,
  dismissNotSaved,
  draftAfterSave,
  mergeNotSaved,
  type NotSaved,
  type SettingsDraft,
} from "./draft";
import type { SavedSetting, SettingsStore, SettingValue } from "./store";

/** The saved settings, the unsaved draft over them, and save and discard. */
export function useSettingsDraft(
  store: SettingsStore,
  /** A draft to start with, for a preview. */
  initialDraft: SettingsDraft = {},
  /** True while the person is looking at the settings: each entry reads the snapshot again. */
  active = true,
) {
  const [saved, setSaved] = useState<SavedSetting[]>([]);
  const [draft, setDraft] = useState<SettingsDraft>(initialDraft);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [loadError, setLoadError] = useState(false);
  const [notSaved, setNotSaved] = useState<NotSaved[]>([]);
  const [saveError, setSaveError] = useState(false);
  const [waiting, setWaiting] = useState<string[]>([]);
  const saveRunning = useRef(false);
  // The version each unsaved edit was made from, kept when the snapshot moves.
  const editedFrom = useRef<Record<string, number | undefined>>({});
  const loadedOnce = useRef(false);

  useEffect(() => {
    let current = true;
    store
      .load()
      .then((loaded) => {
        if (!current) return;
        loadedOnce.current = true;
        setSaved(loaded);
        setWaiting(store.waiting?.() ?? []);
        setLoadError(false);
      })
      .catch(() => {
        if (current) setLoadError(true);
      })
      .finally(() => {
        if (current) setLoading(false);
      });
    // Kept changes the server settled: take the fresh snapshot, and report
    // what was not accepted. The draft stays over it.
    const stop = store.onSettled?.((settled) => {
      if (!current) return;
      setSaved(settled.saved);
      setWaiting(settled.waiting);
      setNotSaved((before) =>
        mergeNotSaved(before, [
          ...settled.refused.map((entry) => ({
            kind: "refused" as const,
            ...entry,
          })),
          ...settled.denied.map((change) => ({
            kind: "denied" as const,
            change,
          })),
        ]),
      );
    });
    return () => {
      current = false;
      stop?.();
    };
  }, [store]);

  // Each entry to the settings reads the snapshot again: another device may
  // have changed a value. The draft stays over it, with the versions it was
  // edited from.
  useEffect(() => {
    if (!active || !loadedOnce.current) return;
    let current = true;
    store
      .load()
      .then((loaded) => {
        if (!current || saveRunning.current) return;
        setSaved(loaded);
        setWaiting(store.waiting?.() ?? []);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [active, store]);

  const change = useCallback(
    (settingKey: string, value: SettingValue) => {
      if (!(settingKey in draft)) {
        editedFrom.current[settingKey] = saved.find(
          (setting) => setting.setting_key === settingKey,
        )?.version;
      }
      // While a Save is in flight the saved value is about to change: an edit
      // back to today's value is a real change then, so it stays in the draft.
      const saving = saveRunning.current;
      setDraft((before) =>
        saving
          ? { ...before, [settingKey]: value }
          : changeSetting(before, settingKey, value, saved),
      );
    },
    [saved, draft],
  );

  const discard = useCallback(() => {
    editedFrom.current = {};
    setDraft(discardDraft());
    setNotSaved([]);
  }, []);

  /** Resolves true when the save went through, false when it failed or was skipped. */
  const save = useCallback(async (): Promise<boolean> => {
    if (saveRunning.current) return false;
    saveRunning.current = true;
    setSaving(true);
    setSaveError(false);
    try {
      const all = buildChanges(saved, draft, editedFrom.current);
      const outcome = await store.save(all);
      // Changes the store did not get through stay in the draft, to retry.
      const unsent = new Set(outcome.unsent);
      const sent = all.filter((change) => !unsent.has(change.change));
      const next = applyOutcome(saved, sent, outcome);
      for (const sentChange of sent)
        delete editedFrom.current[sentChange.setting_key];
      setSaved(next.saved);
      // A change made while the save was in flight stays in the draft.
      setDraft((latest) => draftAfterSave(sent, latest));
      setNotSaved((before) => mergeNotSaved(before, next.notSaved));
      // Settings kept on the device leave the list once a save is answered.
      setWaiting((before) => [
        ...before.filter(
          (key) => !sent.some((change) => change.setting_key === key),
        ),
        ...(outcome.waiting ?? []),
      ]);
      if (unsent.size > 0) {
        setSaveError(true);
        return false;
      }
      return true;
    } catch {
      // The draft stays as it was.
      setSaveError(true);
      return false;
    } finally {
      saveRunning.current = false;
      setSaving(false);
    }
  }, [store, saved, draft]);

  /** Dismisses the refusal or denial of one setting, and no other. */
  const dismissOne = useCallback(
    (settingKey: string) => {
      setNotSaved((before) => dismissNotSaved(before, settingKey));
      store.dismissRefused?.(settingKey);
    },
    [store],
  );

  return {
    saved,
    draft,
    loading,
    saving,
    loadError,
    saveError,
    notSaved,
    /** Keys of the settings kept on this device, not yet sent to the server. */
    waiting,
    changeCount: changeCount(draft),
    /** For the shell's close event: ask Save, Discard or Stay when true. */
    hasUnsavedChanges: changeCount(draft) > 0,
    change,
    save,
    discard,
    dismissOne,
  };
}
