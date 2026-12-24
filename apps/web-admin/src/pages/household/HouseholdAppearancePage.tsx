import { AccentChooser, isSameAccent, type StoredAccent } from "@heem/screens";
import {
  Banner,
  PageHead,
  SaveBar,
  SaveDock,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { HouseholdAccentApi } from "./api";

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
}) {
  const { api, onChangedChange } = props;
  // Undefined until the stored accent is read.
  const [saved, setSaved] = useState<StoredAccent | undefined>();
  const [draft, setDraft] = useState(builtInFallback);
  // Raised by Discard, so the chooser starts again from what is saved.
  const [discards, setDiscards] = useState(0);
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    let current = true;
    api.readAccent().then(
      (found) => {
        if (!current) return;
        setSaved(found ?? builtInFallback);
        setDraft(found ?? builtInFallback);
      },
      (error: unknown) => {
        if (current) setProblem(problemOf(error));
      },
    );
    return () => {
      current = false;
    };
  }, [api]);

  const changed = saved !== undefined && !isSameAccent(draft, saved);
  useEffect(() => {
    onChangedChange?.(changed);
  }, [changed, onChangedChange]);
  useEffect(
    () => () => {
      onChangedChange?.(false);
    },
    [onChangedChange],
  );

  const save = async () => {
    setSaving(true);
    setProblem("");
    try {
      await api.writeAccent(draft);
      setSaved(draft);
    } catch (error) {
      setProblem(problemOf(error));
    } finally {
      setSaving(false);
    }
  };

  // The host asks for a save by raising `saveRequest`.
  const saveNow = useRef(save);
  saveNow.current = save;
  const lastRequest = useRef(props.saveRequest);
  useEffect(() => {
    if (props.saveRequest === lastRequest.current) return;
    lastRequest.current = props.saveRequest;
    saveNow.current().catch(() => {});
  }, [props.saveRequest]);

  return (
    <div className="relative flex min-w-[0] flex-col gap-4 px-pad pb-24">
      <PageHead
        path={["Appearance"]}
        title="Appearance"
        sentence="How every device looks, unless a device or a person has chosen their own."
      />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      {saved === undefined ? null : (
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
      <SaveDock>
        <SaveBar
          changeCount={changed ? 1 : 0}
          saving={saving}
          onDiscard={() => {
            if (saved !== undefined) setDraft(saved);
            setDiscards((count) => count + 1);
            setProblem("");
          }}
          onSave={save}
        />
      </SaveDock>
    </div>
  );
}
