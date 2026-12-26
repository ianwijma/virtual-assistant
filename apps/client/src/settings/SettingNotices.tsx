import { MagnifyingGlass } from "@heem/assets/icons";
import type { HouseholdDeviceName } from "@heem/bridge";
import { Banner, Button, Icon, RefusedChange } from "@heem/ui";
import {
  deviceList,
  idsOf,
  type SettingDefinition,
  type SettingValue,
  settingDefinitions,
  switchesAgain,
  withAssistants,
} from "./store";
import type { useSettingsDraft } from "./useSettingsDraft";

/** A value in words. `devices` gives the names for a list of household devices. */
export function describeValue(
  definition: SettingDefinition,
  value: SettingValue,
  devices: HouseholdDeviceName[] = [],
) {
  if (typeof value === "boolean") return value ? "On" : "Off";
  if (typeof value === "object" && value.kind === "device_list") {
    if (value.device_ids.length === 0) return "No device";
    const names = value.device_ids.map(
      (id) =>
        devices.find((device) => device.device_id === id)?.device_name ??
        "a device without a name here",
    );
    return names.join(", ");
  }
  if (typeof value === "object") return "Own colours";
  return (
    definition.choices?.find((choice) => choice.value === value)?.label ?? value
  );
}

/** What a save left behind: a failure, changes that wait, and changes not saved. */
export function SettingNotices({
  settings,
  assistants = [],
  householdDevices = [],
}: {
  settings: ReturnType<typeof useSettingsDraft>;
  /** The assistants of this device, for their names. */
  assistants?: { assistantId: string; name: string }[];
  /** The household's devices, for their names. */
  householdDevices?: HouseholdDeviceName[];
}) {
  const inWords = (definition: SettingDefinition, value: SettingValue) =>
    describeValue(
      withAssistants(definition, assistants, value),
      value,
      householdDevices,
    );
  // The switches the person changed, on the list as it is saved now: another
  // device may have changed it again since the refusal.
  const mineNow = (
    settingKey: string,
    mine: SettingValue,
    stood: SettingValue | undefined,
  ): SettingValue => {
    if (typeof mine !== "object" || mine.kind !== "device_list") return mine;
    const listOf = (value: SettingValue | undefined) =>
      deviceList(idsOf(value));
    const saved = settings.saved.find((one) => one.setting_key === settingKey);
    return switchesAgain(listOf(stood), mine, listOf(saved?.value ?? stood));
  };
  return (
    <>
      {settings.saveError ? (
        <Banner kind="error">Your changes were not saved. Try again.</Banner>
      ) : null}
      {settings.waiting.length > 0 ? (
        <Banner kind="warning">
          Waiting to send:{" "}
          {settings.waiting
            .map(
              (key) =>
                settingDefinitions.find((d) => d.setting_key === key)?.label ??
                key,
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
            person="another device"
            yours={inWords(definition, entry.change.value)}
            stands={
              entry.current === undefined
                ? "No value"
                : inWords(definition, entry.current)
            }
            onKeep={() => settings.dismissOne(settingKey)}
            // Use mine: put the person's value back in the draft, based on the new version.
            onUseMine={() => {
              settings.dismissOne(settingKey);
              settings.change(
                settingKey,
                mineNow(settingKey, entry.change.value, entry.current),
              );
            }}
          />
        );
      })}
    </>
  );
}
