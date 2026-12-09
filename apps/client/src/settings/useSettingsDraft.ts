import { useCallback, useEffect, useState } from "react";
import {
  applyOutcome,
  buildChanges,
  changeCount,
  changeSetting,
  discardDraft,
  type SettingsDraft,
} from "./draft";
import type {
  RefusedSetting,
  SavedSetting,
  SettingsStore,
  SettingValue,
} from "./store";

/** The saved settings, the unsaved draft over them, and save and discard. */
export function useSettingsDraft(
  store: SettingsStore,
  /** A draft to start with, for a preview. */
  initialDraft: SettingsDraft = {},
) {
  const [saved, setSaved] = useState<SavedSetting[]>([]);
  const [draft, setDraft] = useState<SettingsDraft>(initialDraft);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [refused, setRefused] = useState<RefusedSetting[]>([]);

  useEffect(() => {
    let current = true;
    store.load().then((loaded) => {
      if (!current) return;
      setSaved(loaded);
      setLoading(false);
    });
    return () => {
      current = false;
    };
  }, [store]);

  const change = useCallback(
    (settingKey: string, value: SettingValue) =>
      setDraft((before) => changeSetting(before, settingKey, value, saved)),
    [saved],
  );

  const discard = useCallback(() => {
    setDraft(discardDraft());
    setRefused([]);
  }, []);

  const save = useCallback(async () => {
    setSaving(true);
    try {
      const outcome = await store.save(buildChanges(saved, draft));
      const next = applyOutcome(saved, draft, outcome);
      setSaved(next.saved);
      setDraft(next.draft);
      setRefused(next.refused);
    } finally {
      setSaving(false);
    }
  }, [store, saved, draft]);

  const dismissRefused = useCallback(() => setRefused([]), []);

  return {
    saved,
    draft,
    loading,
    saving,
    refused,
    changeCount: changeCount(draft),
    /** For the shell's close event: ask Save, Discard or Stay when true. */
    hasUnsavedChanges: changeCount(draft) > 0,
    change,
    save,
    discard,
    dismissRefused,
  };
}
