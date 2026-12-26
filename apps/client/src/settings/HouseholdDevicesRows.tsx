import { Setting, SettingsGroup, SettingsLine, Toggle } from "@heem/ui";
import { deviceList, idsOf, type SettingValue } from "./store";
import type { KnownHouseholdDevices } from "./useHouseholdDevices";

/**
 * Which household devices may show and say a person's notifications in full: a
 * switch per device (decision 2312). It says what is never shown there.
 */
export function HouseholdDevicesRows({
  known,
  saved,
  value,
  onChange,
}: {
  known: KnownHouseholdDevices;
  saved: SettingValue | undefined;
  value: SettingValue;
  onChange: (value: SettingValue) => void;
}) {
  const { devices, notLoaded } = known;
  const allowed = new Set(idsOf(value));
  const before = new Set(idsOf(saved));
  const change = (deviceId: string, next: boolean) => {
    // Only devices that are still here stay allowed.
    const ids = devices
      .map((device) => device.device_id)
      .filter((id) => (id === deviceId ? next : allowed.has(id)));
    // One that was removed has no row, so it alone is never a change.
    const isAsSaved = devices.every(
      ({ device_id }) => ids.includes(device_id) === before.has(device_id),
    );
    onChange(isAsSaved && saved !== undefined ? saved : deviceList(ids));
  };
  return (
    <div className="flex flex-col gap-2">
      <SettingsGroup
        heading="Household devices"
        sentence="Which ones may show and say your notifications in full. Everyone in the room can then read or hear them. Only you can change this."
      >
        {notLoaded ? (
          <SettingsLine>
            <span className="type-body text-text-2">
              The devices could not be loaded: home cannot be reached right now.
            </span>
          </SettingsLine>
        ) : (
          devices.map(({ device_id, device_name }) => {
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
                  onCheckedChange={(next) => change(device_id, next)}
                />
              </Setting>
            );
          })
        )}
      </SettingsGroup>
      <p className="type-label m-[0] px-pad text-text-2">
        Approvals never show there. For messages from apps on your computer and
        emails with a login code, the text is never shown there.
      </p>
    </div>
  );
}
