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
import { useState } from "react";
import { formatSize } from "../../models/ModelRows";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type { BackupCopies, BackupCopy, FeaturesInterface } from "./features";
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
  removingKey,
}: ViewProps<BackupCopies> & {
  /** Removing a copy acts at once: it is not an edit of the draft. */
  onRemoveCopy?: (copyKey: string) => void;
  /** The copy whose removal is running. */
  removingKey?: string;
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
            status: copy.copyKey === removingKey ? "working" : undefined,
          }))}
          onConfirm={(id) => onRemoveCopy?.(id.slice(REMOVE_PREFIX.length))}
        />
      ) : null}
    </>
  );
}

export function BackupsPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  // The list is what the server last gave. It is not part of the draft, so it
  // never counts as an unsaved change.
  const [copies, setCopies] = useState<BackupCopy[]>([]);
  const [removing, setRemoving] = useState<string>();
  const periodOf = (backups: BackupCopies) => {
    setCopies(backups.copies);
    return { autoRemoveAfterDays: backups.autoRemoveAfterDays };
  };
  const state = useDraft(
    async () => periodOf(await features.loadBackups()),
    async (period) =>
      periodOf(await features.saveBackups({ ...period, copies })),
    "",
    "features/backups",
  );
  const { showProblem, clearProblem } = state;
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
          draft={{ ...draft, copies }}
          onChange={({ autoRemoveAfterDays }) =>
            onChange({ autoRemoveAfterDays })
          }
          removingKey={removing}
          onRemoveCopy={(copyKey) => {
            setRemoving(copyKey);
            clearProblem();
            features
              .removeBackupCopy(copyKey)
              .then((backups) => setCopies(backups.copies), showProblem)
              .finally(() => setRemoving(undefined));
          }}
        />
      )}
    </FeaturePage>
  );
}
