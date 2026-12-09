import { Field, Select, SettingsGroup, SettingsLine, Toggle } from "@heem/ui";
import { useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type {
  ClipboardDefaults,
  ClipboardHistoryLimit,
  FeaturesInterface,
} from "./features";
import { useDraft } from "./useDraft";

const HISTORY_OPTIONS = [
  { value: "forever", label: "Forever" },
  { value: "one-month", label: "One month" },
  { value: "one-year", label: "One year" },
];

/** A whole number of 1 or more, or undefined. */
export function wholeMegabytes(text: string): number | undefined {
  if (!/^\d+$/.test(text.trim())) return undefined;
  const value = Number(text);
  return value >= 1 ? value : undefined;
}

/** The household defaults for the clipboard. */
export function ClipboardView({
  draft,
  onChange,
}: ViewProps<ClipboardDefaults>) {
  // What is typed in the size field. It may be empty or wrong while typing;
  // only a whole number of 1 or more reaches the draft. Undefined: show the draft's.
  const [typedSize, setTypedSize] = useState<string>();
  const sizeText = typedSize ?? String(draft.sizeLimitMegabytes);
  return (
    <>
      <SettingsGroup
        heading="Defaults"
        sentence="What a new person starts with."
      >
        <SettingsLine>
          <Select
            label="History"
            options={HISTORY_OPTIONS}
            value={draft.historyLimit}
            onValueChange={(historyLimit) =>
              onChange({
                ...draft,
                historyLimit: historyLimit as ClipboardHistoryLimit,
              })
            }
          />
        </SettingsLine>
        <SettingsLine>
          <div className="flex items-center justify-between gap-3">
            <span className="type-body">
              Sync copies from a password manager
            </span>
            <Toggle
              aria-label="Sync copies from a password manager"
              checked={draft.syncPasswordManagerCopies}
              onCheckedChange={(syncPasswordManagerCopies) =>
                onChange({ ...draft, syncPasswordManagerCopies })
              }
            />
          </div>
        </SettingsLine>
        <SettingsLine>
          <Field
            label="Size limit"
            type="number"
            unit="MB"
            value={sizeText}
            message={
              wholeMegabytes(sizeText) === undefined
                ? "Enter a whole number of 1 or more."
                : undefined
            }
            onBlur={() => setTypedSize(undefined)}
            onValueChange={(value) => {
              setTypedSize(value);
              const size = wholeMegabytes(value);
              if (size !== undefined) {
                onChange({ ...draft, sizeLimitMegabytes: size });
              }
            }}
          />
        </SettingsLine>
      </SettingsGroup>
      <p className="type-label text-text-2">
        The admin panel does not show people's clipboard history.
      </p>
    </>
  );
}

export function ClipboardPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadClipboard(),
    (clipboard) => features.saveClipboard(clipboard),
  );
  return (
    <FeaturePage
      path={["Clipboard"]}
      title="Clipboard"
      sentence="The household defaults for the clipboard."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => <ClipboardView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
