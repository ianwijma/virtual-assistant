import {
  Button,
  List,
  Row,
  RowValue,
  Select,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { FeaturePage, type ViewProps } from "./FeaturePage";
import type { BackupCopies, FeaturesInterface } from "./features";
import { useDraft } from "./useDraft";

const AUTO_REMOVE_OPTIONS = [
  { value: "30", label: "After 30 days" },
  { value: "90", label: "After 90 days" },
  { value: "180", label: "After 180 days" },
  { value: "365", label: "After 365 days" },
  { value: "off", label: "Off" },
];

/** The copies made before updates, and when old ones are removed. */
export function BackupsView({ draft, onChange }: ViewProps<BackupCopies>) {
  const markRemoved = (copyKey: string, removed: boolean) =>
    onChange({
      ...draft,
      copies: draft.copies.map((copy) =>
        copy.copyKey === copyKey ? { ...copy, removed } : copy,
      ),
    });
  return (
    <>
      <SettingsGroup
        heading="Copies"
        sentence="A copy is made before each update. The admin's own backups are not in this list."
      >
        {draft.copies.length === 0 ? (
          <SettingsLine>
            <span className="type-body text-text-2">No copies yet.</span>
          </SettingsLine>
        ) : (
          <List>
            {draft.copies.map((copy) => (
              <Row
                key={copy.copyKey}
                dimmed={copy.removed}
                title={`${copy.madeOn}, version ${copy.version}`}
                description={
                  copy.removed
                    ? "Will be removed when you save"
                    : `${copy.sizeMegabytes} MB`
                }
                end={
                  <>
                    <RowValue>{`${copy.sizeMegabytes} MB`}</RowValue>
                    <Button
                      kind="quiet"
                      size="small"
                      aria-label={`${copy.removed ? "Keep" : "Remove"} the copy of ${copy.madeOn}`}
                      onClick={() => markRemoved(copy.copyKey, !copy.removed)}
                    >
                      {copy.removed ? "Keep" : "Remove"}
                    </Button>
                  </>
                }
              />
            ))}
          </List>
        )}
      </SettingsGroup>
      <SettingsGroup heading="Removing old copies">
        <SettingsLine>
          <Select
            label="Remove copies on their own"
            hint="Copies marked for removal are removed when you save."
            options={AUTO_REMOVE_OPTIONS}
            value={
              draft.autoRemoveAfterDays === null
                ? "off"
                : String(draft.autoRemoveAfterDays)
            }
            onValueChange={(value) =>
              onChange({
                ...draft,
                autoRemoveAfterDays: value === "off" ? null : Number(value),
              })
            }
          />
        </SettingsLine>
      </SettingsGroup>
    </>
  );
}

export function BackupsPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const state = useDraft(features.loadBackups, features.saveBackups);
  return (
    <FeaturePage
      path={["Backups"]}
      title="Backups"
      sentence="Copies of the household made before updates."
      state={state}
    >
      {(draft, onChange) => <BackupsView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}
