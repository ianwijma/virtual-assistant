import { Trash } from "@heem/assets/icons";
import {
  DangerSection,
  Icon,
  List,
  Row,
  RowValue,
  Select,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { formatSize } from "../../models/ModelRows";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type { BackupCopies, FeaturesInterface } from "./features";
import { useDraft } from "./useDraft";

const AUTO_REMOVE_OPTIONS = [
  { value: "30", label: "After 30 days" },
  { value: "90", label: "After 90 days" },
  { value: "180", label: "After 180 days" },
  { value: "365", label: "After 365 days" },
  { value: "off", label: "Off" },
];

const REMOVE_PREFIX = "remove-";

/** The copies made before updates, and when old ones are removed. */
export function BackupsView({
  draft,
  onChange,
  onRemoveCopy,
}: ViewProps<BackupCopies> & {
  /** Removing a copy acts at once: it is not an edit of the draft. */
  onRemoveCopy?: (copyKey: string) => void;
}) {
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
                title={`${copy.madeOn}, version ${copy.version}`}
                end={<RowValue>{formatSize(copy.sizeBytes)}</RowValue>}
              />
            ))}
          </List>
        )}
      </SettingsGroup>
      <SettingsGroup heading="Removing old copies">
        <SettingsLine>
          <Select
            label="Remove copies on their own"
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
      {draft.copies.length > 0 ? (
        <DangerSection
          sentence="A removed copy cannot be brought back."
          actions={draft.copies.map((copy) => ({
            id: `${REMOVE_PREFIX}${copy.copyKey}`,
            icon: <Icon icon={Trash} />,
            title: `Remove the copy of ${copy.madeOn}`,
            summary: `Removes the ${formatSize(copy.sizeBytes)} copy of version ${copy.version}.`,
            consequence: `The copy of ${copy.madeOn} is removed at once. You cannot go back to it.`,
            word: "Remove",
          }))}
          onConfirm={(id) => onRemoveCopy?.(id.slice(REMOVE_PREFIX.length))}
        />
      ) : null}
    </>
  );
}

export function BackupsPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadBackups(),
    (backups) => features.saveBackups(backups),
  );
  const { applyToBoth, showProblem } = state;
  return (
    <FeaturePage
      path={["Backups"]}
      title="Backups"
      sentence="Copies of the household made before updates."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <BackupsView
          draft={draft}
          onChange={onChange}
          onRemoveCopy={(copyKey) => {
            features.removeBackupCopy(copyKey).then(
              () =>
                applyToBoth((value) => ({
                  ...value,
                  copies: value.copies.filter(
                    (copy) => copy.copyKey !== copyKey,
                  ),
                })),
              showProblem,
            );
          }}
        />
      )}
    </FeaturePage>
  );
}
