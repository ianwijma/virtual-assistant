import { MagnifyingGlass } from "@heem/assets/icons";
import { Banner, Button, Icon, RefusedChange } from "@heem/ui";
import {
  type SettingDefinition,
  type SettingValue,
  settingDefinitions,
  withAssistants,
} from "./store";
import type { useSettingsDraft } from "./useSettingsDraft";

export function describeValue(
  definition: SettingDefinition,
  value: SettingValue,
) {
  if (typeof value === "boolean") return value ? "On" : "Off";
  if (typeof value === "object" && value.kind === "device_list") {
    const count = value.device_ids.length;
    if (count === 0) return "No device";
    return count === 1 ? "1 device" : `${count} devices`;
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
}: {
  settings: ReturnType<typeof useSettingsDraft>;
  /** The assistants of this device, for their names. */
  assistants?: { assistantId: string; name: string }[];
}) {
  const inWords = (definition: SettingDefinition, value: SettingValue) =>
    describeValue(withAssistants(definition, assistants, value), value);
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
            person="Another device"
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
              settings.change(settingKey, entry.change.value);
            }}
          />
        );
      })}
    </>
  );
}
