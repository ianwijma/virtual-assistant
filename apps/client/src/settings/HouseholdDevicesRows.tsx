import type { HouseholdDeviceName } from "@heem/bridge";
import { Setting, SettingsGroup, Toggle } from "@heem/ui";
import { deviceList, type SettingValue } from "./store";

/** The ids in a value of the setting; none for a value that is no list. */
export function idsOf(value: SettingValue | undefined): string[] {
  return typeof value === "object" && value.kind === "device_list"
    ? value.device_ids
    : [];
}

/**
 * Which household devices may show and say a person's notifications in full: a
 * switch per device (decision 2312). It says what is never shown there.
 */
export function HouseholdDevicesRows({
  devices,
  saved,
  value,
  onChange,
}: {
  devices: HouseholdDeviceName[];
  saved: SettingValue | undefined;
  value: SettingValue;
  onChange: (value: SettingValue) => void;
}) {
  const allowed = new Set(idsOf(value));
  const before = new Set(idsOf(saved));
  return (
    <div className="flex flex-col gap-2">
      <SettingsGroup
        heading="Household devices"
        sentence="Which ones may show and say your notifications in full. Everyone in the room can then read or hear them. Only you can change this."
      >
        {devices.map(({ device_id, device_name }) => {
          const on = allowed.has(device_id);
          return (
            <Setting
              key={device_id}
              title={device_name}
              description={
                on
                  ? "Shows and says the title and the text."
                  : "Says only that there is something for you."
              }
              changed={on !== before.has(device_id)}
            >
              <Toggle
                aria-label={device_name}
                checked={on}
                onCheckedChange={(next) => {
                  // Only devices that are still here stay allowed.
                  const ids = devices
                    .map((device) => device.device_id)
                    .filter((id) =>
                      id === device_id ? next : allowed.has(id),
                    );
                  onChange(deviceList(ids));
                }}
              />
            </Setting>
          );
        })}
      </SettingsGroup>
      <p className="type-label m-[0] px-pad text-text-2">
        Never shown there: approvals, messages from apps on your computer, and
        emails with a login code.
      </p>
    </div>
  );
}
