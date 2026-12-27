import { AccentChooser, isSameAccent, type StoredAccent } from "@heem/screens";
import { Banner, PageHead, SettingsGroup, SettingsLine } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { PageSaveBar } from "../../frame/PageSaveBar";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import type { HouseholdAccentApi } from "./api";

/** The name of the unsaved accent, kept for the tab. */
export const APPEARANCE_FORM = "panel/appearance";

const problemOf = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

const builtInFallback: StoredAccent = { name: "tide" };

/** The household's appearance: the accent, saved with the Save bar. */
export function HouseholdAppearancePage(props: {
  api: HouseholdAccentApi;
  /** Tells the host whether the page holds unsaved changes. */
  onChangedChange?: (changed: boolean) => void;
  /** The host asks for a save by raising this number. */
  saveRequest?: number;
  /** A save failed: the change is still on the page. */
  onSaveFailed?: () => void;
}) {
  const { api, onChangedChange, onSaveFailed } = props;
  // Undefined until the stored accent is read.
  const [saved, setSaved] = useState<StoredAccent | undefined>();
  // What was chosen before the browser loaded the page again.
  const [kept] = useState(() => keptTyped<StoredAccent>(APPEARANCE_FORM));
  const [draft, setDraft] = useState(kept ?? builtInFallback);
  // Raised by Discard, so the chooser starts again from what is saved.
  const [discards, setDiscards] = useState(0);
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    let current = true;
    let loaded = false;
    const read = () =>
      api.readAccent().then(
        (found) => {
          // A first answer that came already keeps the draft over it.
          if (!current || loaded) return;
          loaded = true;
          setSaved(found ?? builtInFallback);
          setDraft(kept ?? found ?? builtInFallback);
          setProblem("");
        },
        (error: unknown) => {
          if (current && !loaded) setProblem(problemOf(error));
        },
      );
    // A first read that failed is tried again once the server is back.
    const stopReconnect = api.onReconnect(() => {
      if (!loaded) void read();
    });
    void read();
    return () => {
      current = false;
      stopReconnect();
    };
  }, [api, kept]);

  const changed = saved !== undefined && !isSameAccent(draft, saved);
  // Until the page is loaded, what was kept stays kept.
  useKeptWhileOpen(
    APPEARANCE_FORM,
    saved === undefined ? kept : changed ? draft : undefined,
  );
  useEffect(() => {
    onChangedChange?.(changed);
  }, [changed, onChangedChange]);
  useEffect(
    () => () => {
      onChangedChange?.(false);
    },
    [onChangedChange],
  );

  // Saves run one after the other. The leave sheet can ask for one while
  // another runs: then only the newest says how it ended.
  const runningSave = useRef<Promise<void>>(Promise.resolve());
  const newestSave = useRef(0);
  const save = () => {
    const thisSave = ++newestSave.current;
    const isNewest = () => thisSave === newestSave.current;
    setSaving(true);
    setProblem("");
    runningSave.current = runningSave.current.then(async () => {
      try {
        await api.writeAccent(draft);
        setSaved(draft);
      } catch (error) {
        if (isNewest()) {
          setProblem(problemOf(error));
          onSaveFailed?.();
        }
      } finally {
        if (isNewest()) setSaving(false);
      }
    });
  };

  // The host asks for a save by raising `saveRequest`.
  const saveNow = useRef(save);
  saveNow.current = save;
  const lastRequest = useRef(props.saveRequest);
  useEffect(() => {
    if (props.saveRequest === lastRequest.current) return;
    lastRequest.current = props.saveRequest;
    saveNow.current();
  }, [props.saveRequest]);

  return (
    <div className="flex min-w-[0] flex-col gap-4 px-pad">
      <PageHead
        path={["Appearance"]}
        title="Appearance"
        sentence="How every device looks, unless a device or a person has chosen their own."
      />
      {saved === undefined ? (
        problem ? (
          <Banner kind="error">{problem}</Banner>
        ) : null
      ) : (
        <SettingsGroup
          heading="Accent"
          sentence="Used on every device unless a device or a person sets their own."
        >
          <SettingsLine>
            <div className="flex w-full min-w-[0] flex-col gap-4">
              <AccentChooser
                key={discards}
                label="Household accent"
                changed={changed}
                value={draft}
                onValueChange={setDraft}
                previewDevices={["phone", "tablet", "desktop", "admin"]}
                previewLabel="Preview, on all four devices"
              />
            </div>
          </SettingsLine>
        </SettingsGroup>
      )}
      <PageSaveBar
        problem={saved === undefined ? "" : problem}
        changeCount={changed ? 1 : 0}
        saving={saving}
        onDiscard={() => {
          if (saved !== undefined) setDraft(saved);
          setDiscards((count) => count + 1);
          setProblem("");
        }}
        onSave={save}
      />
    </div>
  );
}
