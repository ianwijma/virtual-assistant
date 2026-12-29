import type {
  Bridge,
  DeviceIdentity,
  DeviceSettings,
  SettingOwner,
} from "@heem/bridge";

/**
 * The settings of this device in the device copy, and its changes that still
 * wait. The copy also holds the settings of other devices: those of every
 * household device, or of the person's other devices. They are left out, and
 * so is everything while the device has no id. Rejects when the id could not
 * be read.
 */
export async function readOwnDeviceSettings(
  bridge: Bridge,
): Promise<DeviceSettings> {
  const [identity, reply] = await Promise.all([
    bridge.request("device_copy.identity_read", {}),
    bridge.request("device_copy.settings_read", {}),
  ]);
  // A failed read is not a device without settings: the caller keeps what it has.
  if (identity.type !== "device_copy.identity")
    throw new Error("The device's own id could not be read.");
  const { device_id } = identity.body as DeviceIdentity;
  const { settings, waiting_changes } = reply.body as DeviceSettings;
  const isOwn = ({ owner }: { owner: SettingOwner }) =>
    device_id !== undefined &&
    owner.type === "device" &&
    owner.device === device_id;
  return {
    settings: settings.filter(isOwn),
    waiting_changes: waiting_changes.filter(isOwn),
  };
}
