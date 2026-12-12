import { MagnifyingGlass } from "@heem/assets/icons";
import {
  Banner,
  Button,
  Icon,
  LeaveSheetLayer,
  List,
  PageHead,
  RefusedChange,
  SaveBar,
  SaveDock,
  Search,
  Segmented,
  Setting,
  SettingsField,
  SettingsGroup,
  saveRoom,
  Toggle,
} from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import type { SettingsDraft } from "./draft";
import {
  type SettingDefinition,
  type SettingsStore,
  type SettingValue,
  settingDefinitions,
  settingsGroups,
} from "./store";
import { useSettingsDraft } from "./useSettingsDraft";

export type SettingsViewProps = {
  store: SettingsStore;
  /**
   * Told when the count of unsaved changes goes between none and some. The
   * shell's close event uses it to ask Save, Discard or Stay.
   */
  onUnsavedChanges?: (hasUnsavedChanges: boolean) => void;
  /** A draft to start with, for a preview. */
  initialDraft?: SettingsDraft;
  /** When false, the view ignores keys (it is hidden, or the card list is open). */
  active?: boolean;
  /** Called when the person leaves Settings. */
  onLeave?: () => void;
};

const matches = (text: string, search: string) =>
  text.toLowerCase().includes(search.trim().toLowerCase());

function describeValue(definition: SettingDefinition, value: SettingValue) {
  if (typeof value === "boolean") return value ? "On" : "Off";
  return (
    definition.choices?.find((choice) => choice.value === value)?.label ?? value
  );
}

/**
 * The settings of this device: groups with a search, the group's settings,
 * and the Save bar. The third column (the chosen setting's page) is left out
 * for now.
 */
export function SettingsView({
  store,
  onUnsavedChanges,
  initialDraft,
  active = true,
  onLeave,
}: SettingsViewProps) {
  const settings = useSettingsDraft(store, initialDraft, active);
  const [search, setSearch] = useState("");
  const [asking, setAsking] = useState(false);
  const [leaveAfterSave, setLeaveAfterSave] = useState(false);
  const [chosenGroupId, setChosenGroupId] = useState(
    settingsGroups[0].group_id,
  );

  useEffect(
    () => onUnsavedChanges?.(settings.hasUnsavedChanges),
    [settings.hasUnsavedChanges, onUnsavedChanges],
  );

  const { hasUnsavedChanges, saving } = settings;
  // Esc clears a search first, then leaves; unsaved changes ask first.
  useEffect(() => {
    if (!active || asking) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (search) setSearch("");
      else if (saving) return;
      else if (hasUnsavedChanges) setAsking(true);
      else onLeave?.();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [active, asking, search, saving, hasUnsavedChanges, onLeave]);

  // After a Save from the leave sheet: leave only when nothing was refused or kept back.
  useEffect(() => {
    if (!leaveAfterSave || settings.saving) return;
    setLeaveAfterSave(false);
    if (settings.notSaved.length === 0 && !hasUnsavedChanges) onLeave?.();
  }, [
    leaveAfterSave,
    settings.saving,
    settings.notSaved,
    hasUnsavedChanges,
    onLeave,
  ]);

  const changedLabels = settingDefinitions
    .filter((definition) => definition.setting_key in settings.draft)
    .map((definition) => definition.label);

  // A search filters on the label and the sentence of a setting.
  const found = useMemo(
    () =>
      settingDefinitions.filter(
        (definition) =>
          !search.trim() ||
          matches(definition.label, search) ||
          matches(definition.description, search),
      ),
    [search],
  );
  const visibleGroups = settingsGroups.filter((group) =>
    found.some((definition) => definition.group_id === group.group_id),
  );
  // While searching, every group that has a hit is shown; otherwise the chosen one.
  const shownGroups = search.trim()
    ? visibleGroups
    : settingsGroups.filter((group) => group.group_id === chosenGroupId);

  const shownValue = (settingKey: string): SettingValue => {
    if (settingKey in settings.draft) return settings.draft[settingKey];
    return (
      settings.saved.find((saved) => saved.setting_key === settingKey)?.value ??
      settingDefinitions.find((d) => d.setting_key === settingKey)?.starts_as ??
      false
    );
  };

  const line = (definition: SettingDefinition) => {
    const value = shownValue(definition.setting_key);
    const changed = definition.setting_key in settings.draft;
    if (definition.choices) {
      return (
        <SettingsField
          key={definition.setting_key}
          label={definition.label}
          changed={changed}
          className="px-pad py-3"
        >
          <Segmented
            aria-label={definition.label}
            block
            options={definition.choices}
            value={String(value)}
            onValueChange={(next) =>
              settings.change(definition.setting_key, next)
            }
          />
        </SettingsField>
      );
    }
    return (
      <Setting
        key={definition.setting_key}
        title={definition.label}
        description={definition.description}
        changed={changed}
      >
        <Toggle
          aria-label={definition.label}
          checked={value === true}
          onCheckedChange={(next) =>
            settings.change(definition.setting_key, next)
          }
        />
      </Setting>
    );
  };

  if (settings.loading) return null;
  if (settings.loadError)
    return (
      <div className="flex h-dvh w-full flex-col">
        <Banner kind="error">The settings could not be loaded.</Banner>
      </div>
    );

  return (
    <div className="relative flex h-dvh min-h-[0] w-full">
      {/* First column: the groups, with the search. */}
      <nav
        aria-label="Settings groups"
        className="flex w-64 flex-none flex-col gap-3 border-line border-r border-solid p-4"
      >
        <Search
          aria-label="Search settings"
          placeholder="Search settings"
          value={search}
          onValueChange={setSearch}
        />
        <List>
          {visibleGroups.map((group) => (
            <button
              key={group.group_id}
              type="button"
              aria-current={
                !search.trim() && group.group_id === chosenGroupId
                  ? "true"
                  : undefined
              }
              onClick={() => {
                setSearch("");
                setChosenGroupId(group.group_id);
              }}
              className={`type-body flex min-h-row w-full cursor-pointer items-center rounded-md border-0 px-pad text-left text-text ${
                !search.trim() && group.group_id === chosenGroupId
                  ? "bg-accent/15"
                  : "bg-transparent"
              }`}
            >
              {group.label}
            </button>
          ))}
        </List>
        {visibleGroups.length === 0 ? (
          <p className="m-[0] type-label text-text-2">
            <Icon icon={MagnifyingGlass} small /> No setting matches.
          </p>
        ) : null}
      </nav>
      {/* Second column: the group's settings. */}
      <div
        className={`flex min-w-[0] flex-1 flex-col gap-6 overflow-y-auto p-6 ${
          settings.changeCount > 0 ? saveRoom : ""
        }`}
      >
        <PageHead title="Settings" sentence="The settings of this device." />
        {settings.saveError ? (
          <Banner kind="error">Your changes were not saved. Try again.</Banner>
        ) : null}
        {settings.waiting.length > 0 ? (
          <Banner kind="warning">
            Waiting to send:{" "}
            {settings.waiting
              .map(
                (key) =>
                  settingDefinitions.find((d) => d.setting_key === key)
                    ?.label ?? key,
              )
              .join(", ")}
            . Sent when the server can be reached.
          </Banner>
        ) : null}
        {settings.notSaved.map((entry) => {
          const settingKey = entry.change.setting_key;
          const definition = settingDefinitions.find(
            (candidate) => candidate.setting_key === settingKey,
          );
          if (!definition) return null;
          if (entry.kind === "denied") {
            return (
              <Banner
                key={settingKey}
                kind="error"
                action={
                  <Button
                    size="small"
                    onClick={() => settings.dismissOne(settingKey)}
                  >
                    Dismiss
                  </Button>
                }
              >
                {definition.label} was not changed. You may not change this
                setting.
              </Banner>
            );
          }
          return (
            <RefusedChange
              key={settingKey}
              plain
              icon={<Icon icon={MagnifyingGlass} small />}
              recordName={definition.label}
              // The refusal has no name yet: https://github.com/ianwijma/virtual-assistant/issues/158
              person="Another device"
              yours={describeValue(definition, entry.change.value)}
              stands={
                entry.current === undefined
                  ? "No value"
                  : describeValue(definition, entry.current)
              }
              onKeep={() => settings.dismissOne(settingKey)}
              // Use mine: put the person's value back in the draft, based on the new version.
              onUseMine={() => {
                settings.dismissOne(settingKey);
                settings.change(settingKey, entry.change.value);
              }}
            />
          );
        })}
        {shownGroups.map((group) => (
          <SettingsGroup key={group.group_id} heading={group.label}>
            {found
              .filter((definition) => definition.group_id === group.group_id)
              .map(line)}
          </SettingsGroup>
        ))}
      </div>
      <SaveDock>
        <SaveBar
          changeCount={settings.changeCount}
          saving={settings.saving}
          onSave={settings.save}
          onDiscard={settings.discard}
        />
      </SaveDock>
      <LeaveSheetLayer
        open={asking}
        changes={changedLabels}
        onSave={async () => {
          setAsking(false);
          // After a failed save, stay in Settings.
          if (await settings.save()) setLeaveAfterSave(true);
        }}
        onDiscard={() => {
          setAsking(false);
          settings.discard();
          onLeave?.();
        }}
        onStay={() => setAsking(false)}
      />
    </div>
  );
}
