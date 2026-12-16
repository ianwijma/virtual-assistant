import type {
  Bridge,
  DeviceIdentity,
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
import {
  announcePinnedAreas,
  requestPinnedAreas,
} from "../launcher/launcherHost";

const SETTING_KEY = "pinned_areas";

/** Where the saved four stand: whose setting it is and the version the page saw. */
type SavedFour = { owner?: SettingOwner; version?: Version };

/**
 * The four areas on the bar of this device. They are read from the
 * `pinned_areas` setting at start (until then the launcher's four, or the
 * defaults) and every change is saved with `device_copy.settings_save`.
 */
export function usePinnedAreas(
  bridge: Bridge,
): [string[], (keys: string[]) => void] {
  const [barKeys, setBarKeys] = useState(defaultBarKeys);
  const saved = useRef<SavedFour>({});
  // Saves go one after the other, each on the version the one before made.
  const queue = useRef<Promise<void>>(Promise.resolve());

  // The saved four are the one source. Until they are read, the launcher's
  // four stand in; a launcher reply that comes after the read is ignored.
  const readDone = useRef(false);
  useEffect(
    () =>
      requestPinnedAreas((keys) => {
        if (!readDone.current) setBarKeys(keys);
      }),
    [],
  );

  useEffect(() => {
    let live = true;
    bridge
      .request("device_copy.settings_read", {})
      .then((reply) => {
        const { settings, waiting_changes } = reply.body as DeviceSettings;
        const stored = settings.find(
          (entry) =>
            entry.setting_key === SETTING_KEY && entry.owner.type === "device",
        );
        const kept = waiting_changes.find(
          (entry) =>
            entry.setting_key === SETTING_KEY && entry.owner.type === "device",
        );
        saved.current = {
          owner: stored?.owner ?? kept?.owner,
          version: stored?.version ?? kept?.based_on_version,
        };
        const keys = pinnedAreasToKeys(kept?.value ?? stored?.value);
        if (live) readDone.current = true;
        if (live && keys) {
          setBarKeys(keys);
          announcePinnedAreas(keys);
        }
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [bridge]);

  const save = useCallback(
    async (keys: string[]) => {
      if (!saved.current.owner) {
        const reply = await bridge.request("device_copy.identity_read", {});
        const { device_id } = reply.body as DeviceIdentity;
        if (!device_id) return;
        saved.current.owner = { type: "device", device: device_id };
      }
      const owner = saved.current.owner;
      const reply = await bridge.request("device_copy.settings_save", {
        changes: [
          {
            owner,
            setting_key: SETTING_KEY,
            value: keysToPinnedAreas(keys),
            based_on_version: saved.current.version,
          },
        ],
      });
      const outcome = (reply.body as DeviceSettingsSaved).results.find(
        (result) => result.setting_key === SETTING_KEY,
      )?.outcome;
      if (outcome?.type === "applied") saved.current.version = outcome.version;
      else if (outcome?.type === "stale")
        saved.current.version = outcome.current_version;
    },
    [bridge],
  );

  const change = useCallback(
    (keys: string[]) => {
      setBarKeys(keys);
      // The launcher's chips follow the four.
      announcePinnedAreas(keys);
      queue.current = queue.current.then(() => save(keys)).catch(() => {});
    },
    [save],
  );

  return [barKeys, change];
}
