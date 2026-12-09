import { Field, Select, SettingsGroup, SettingsLine, Toggle } from "@heem/ui";
import { FeaturePage, type ViewProps } from "./FeaturePage";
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

/** The household defaults for the clipboard. */
export function ClipboardView({
  draft,
  onChange,
}: ViewProps<ClipboardDefaults>) {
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
            value={String(draft.sizeLimitMegabytes)}
            onValueChange={(value) =>
              onChange({ ...draft, sizeLimitMegabytes: Number(value) || 0 })
            }
          />
        </SettingsLine>
      </SettingsGroup>
      <p className="type-label text-text-2">
        The admin panel does not show people's clipboard history.
      </p>
    </>
  );
}

export function ClipboardPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadClipboard, features.saveClipboard);
  return (
    <FeaturePage
      path={["Clipboard"]}
      title="Clipboard"
      sentence="The household defaults for the clipboard."
      state={state}
    >
      {(draft, onChange) => <ClipboardView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
