import type {
  Bridge,
  DeviceIdentity,
  DeviceSettingSaveOutcome,
  DeviceSettings,
  DeviceSettingsSaved,
  SettingOwner,
  Version,
} from "@heem/bridge";
import {
  defaultBarKeys,
  keysToPinnedAreas,
  pinnedAreasToKeys,
} from "@heem/screens";
import { useCallback, useEffect, useRef, useState } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { readOwnDeviceSettings } from "./ownDeviceSettings";

const SETTING_KEY = "pinned_areas";

/** Where a saved setting stands: whose setting it is and the version the page saw. */
export type SavedSetting = { owner?: SettingOwner; version?: Version };

/**
 * The value, owner and version of one setting in what `readOwnDeviceSettings`
 * gave. The newest change still waiting wins over the stored value.
 */
export function readDeviceSetting(
  own: DeviceSettings,
  settingKey: string,
): { value: unknown; saved: SavedSetting } {
  const isSetting = (entry: { setting_key: string }) =>
    entry.setting_key === settingKey;
  const stored = own.settings.find(isSetting);
  const kept = own.waiting_changes.filter(isSetting).at(-1);
  return {
    value: kept?.value ?? stored?.value,
    saved: {
      owner: stored?.owner ?? kept?.owner,
      version: stored?.version ?? kept?.based_on_version,
    },
  };
}

/**
 * Save one device setting with `device_copy.settings_save`, on the version
 * in `saved`, which is moved on to the version the save made.
 */
export async function saveDeviceSetting(
  ...asked: Parameters<typeof tryToSaveDeviceSetting>
): Promise<void> {
  await tryToSaveDeviceSetting(...asked);
}

/**
 * The same, and gives how it ended, such as `waiting`: kept here until home can
 * be reached. None on a device without an id.
 */
export async function tryToSaveDeviceSetting(
  bridge: Bridge,
  saved: SavedSetting,
  settingKey: string,
  value: unknown,
): Promise<DeviceSettingSaveOutcome["type"] | undefined> {
  if (!saved.owner) {
    const reply = await bridge.request("device_copy.identity_read", {});
    const { device_id } = reply.body as DeviceIdentity;
    if (!device_id) return undefined;
    saved.owner = { type: "device", device: device_id };
  }
  const reply = await bridge.request("device_copy.settings_save", {
    changes: [
      {
        owner: saved.owner,
        setting_key: settingKey,
        value,
        based_on_version: saved.version,
      },
    ],
  });
  const outcome = (reply.body as DeviceSettingsSaved).results.find(
    (result) => result.setting_key === settingKey,
  )?.outcome;
  if (outcome?.type === "applied") saved.version = outcome.version;
  else if (outcome?.type === "stale") saved.version = outcome.current_version;
  return outcome?.type;
}

/**
 * Save the four, on the version that is there now: another window of this
 * computer may have changed them since they were read.
 */
export async function savePinnedAreas(
  bridge: Bridge,
  keys: readonly string[],
): Promise<void> {
  const own = await readOwnDeviceSettings(bridge);
  const { saved } = readDeviceSetting(own, SETTING_KEY);
  await saveDeviceSetting(bridge, saved, SETTING_KEY, keysToPinnedAreas(keys));
}

/**
 * The four areas on the bar of this device. They are read from the
 * `pinned_areas` setting at start (until then the launcher's four, or the
 * defaults) and every change is saved with `device_copy.settings_save`.
 */
export function usePinnedAreas(
  bridge: Bridge,
  /**
   * The four a device with none saved starts with. Given, the launcher's four
   * are not asked for (a household tablet has no launcher). Default: the
   * personal four.
   */
  startingKeys?: string[],
): [string[], (keys: string[]) => void] {
  const { otherWindows } = usePlatform();
  const [barKeys, setBarKeys] = useState(startingKeys ?? defaultBarKeys);
  // Saves go one after the other, each on the version the one before made.
  const queue = useRef<Promise<void>>(Promise.resolve());

  // The saved four are the one source. Until they are read, the launcher's
  // four stand in; a launcher reply that comes after the read is ignored.
  const readDone = useRef(false);
  const withLauncher = startingKeys === undefined;
  useEffect(() => {
    if (!withLauncher) return;
    otherWindows?.requestPinnedAreas((keys) => {
      if (!readDone.current) setBarKeys(keys);
    });
  }, [withLauncher, otherWindows]);
  // They were changed in the launcher.
  useEffect(() => {
    if (!withLauncher) return;
    return otherWindows?.onPinnedAreasChanged(setBarKeys);
  }, [withLauncher, otherWindows]);

  useEffect(() => {
    let live = true;
    const load = () =>
      readOwnDeviceSettings(bridge)
        .then((own) => {
          const keys = pinnedAreasToKeys(
            readDeviceSetting(own, SETTING_KEY).value,
          );
          if (live) readDone.current = true;
          if (live && keys) {
            setBarKeys(keys);
            otherWindows?.announcePinnedAreas(keys);
          }
        })
        .catch(() => {});
    load();
    // An admin sets the four of a household device in the admin panel: they
    // change while the bar is on the screen. A person's own device sets them
    // itself, and a read between two of its saves would undo the second.
    const stop = withLauncher
      ? undefined
      : bridge.on("device_copy.settings_changed", load);
    return () => {
      live = false;
      stop?.();
    };
  }, [bridge, withLauncher, otherWindows]);

  const change = useCallback(
    (keys: string[]) => {
      setBarKeys(keys);
      // The launcher's chips follow the four.
      otherWindows?.announcePinnedAreas(keys);
      queue.current = queue.current
        .then(() => savePinnedAreas(bridge, keys))
        .catch(() => {});
    },
    [bridge, otherWindows],
  );

  return [barKeys, change];
}
