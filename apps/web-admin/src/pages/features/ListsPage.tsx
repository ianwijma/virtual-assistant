import {
  Button,
  Field,
  List,
  Row,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type { FeaturesInterface, HouseholdLists } from "./features";
import { useDraft } from "./useDraft";

/** The household lists: rename a list, remove an entry. */
export function ListsView({
  draft,
  onChange,
  readOnly = false,
}: ViewProps<HouseholdLists> & {
  /** The server has no message to change them: show, do not edit. */
  readOnly?: boolean;
}) {
  const renameList = (listKey: string, name: string) =>
    onChange({
      lists: draft.lists.map((list) =>
        list.listKey === listKey ? { ...list, name } : list,
      ),
    });
  const removeEntry = (listKey: string, entryKey: string) =>
    onChange({
      lists: draft.lists.map((list) =>
        list.listKey === listKey
          ? {
              ...list,
              entries: list.entries.filter(
                (entry) => entry.entryKey !== entryKey,
              ),
            }
          : list,
      ),
    });
  return (
    <>
      {draft.lists.map((list) => (
        <SettingsGroup key={list.listKey} heading={list.name}>
          {readOnly ? null : (
            <SettingsLine>
              <Field
                label="Name"
                value={list.name}
                onValueChange={(name) => renameList(list.listKey, name)}
              />
            </SettingsLine>
          )}
          {list.entries.length === 0 ? (
            <p className="type-body text-text-2">This list is empty.</p>
          ) : (
            <List>
              {list.entries.map((entry) => (
                <Row
                  key={entry.entryKey}
                  dimmed={entry.done}
                  title={entry.text}
                  description={entry.done ? "Done" : undefined}
                  end={
                    readOnly ? undefined : (
                      <Button
                        kind="quiet"
                        size="small"
                        aria-label={`Remove ${entry.text} from ${list.name}`}
                        onClick={() =>
                          removeEntry(list.listKey, entry.entryKey)
                        }
                      >
                        Remove
                      </Button>
                    )
                  }
                />
              ))}
            </List>
          )}
        </SettingsGroup>
      ))}
      <p className="type-label text-text-2">
        Private lists are not shown here.
      </p>
    </>
  );
}

export function ListsPage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const state = useDraft(
    () => features.loadLists(),
    (lists) => features.saveLists(lists),
  );
  return (
    <FeaturePage
      path={["Lists"]}
      title="Lists"
      sentence="The lists the household shares."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <ListsView
          draft={draft}
          onChange={onChange}
          readOnly={!features.canEdit.lists}
        />
      )}
    </FeaturePage>
  );
}
