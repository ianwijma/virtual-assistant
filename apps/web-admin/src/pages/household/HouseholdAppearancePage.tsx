import {
  AccentPicker,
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
  const [saved, setSaved] = useState<string | undefined>();
  const [draft, setDraft] = useState("tide");
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    let current = true;
    api.readAccentName().then(
      (found) => {
        if (!current) return;
        setSaved(found ?? "tide");
        setDraft(found ?? "tide");
      },
      (error: unknown) => {
        if (current) setProblem(problemOf(error));
      },
    );
    return () => {
      current = false;
    };
  }, [api]);

  const changed = saved !== undefined && draft !== saved;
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
      await api.writeAccentName(draft);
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
            <AccentPicker
              label="Household accent"
              builtInOnly
              changed={changed}
              value={{ kind: "accent", accent: draft }}
              onValueChange={(choice) => {
                if (choice.kind === "accent") setDraft(choice.accent);
              }}
              previewDevices={["phone", "tablet", "desktop", "admin"]}
              previewLabel="Preview, on all four devices"
            />
          </SettingsLine>
        </SettingsGroup>
      )}
      <SaveDock>
        <SaveBar
          changeCount={changed ? 1 : 0}
          saving={saving}
          onDiscard={() => {
            if (saved !== undefined) setDraft(saved);
            setProblem("");
          }}
          onSave={save}
        />
      </SaveDock>
    </div>
  );
}
