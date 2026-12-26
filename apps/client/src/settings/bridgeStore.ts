// The settings store over the bridge: the page asks the core for the copy of
// the settings this device holds, and saves a change through the core, which
// sends it to the server. Messages: crates/protocol/src/device_copy.rs.

import type {
  Bridge,
  DeviceSettings,
  DeviceSettingsChanged,
  DeviceSettingsSaved,
  DeviceSyncState,
  SettingOwner,
} from "@heem/bridge";
import { accentFromWire, accentToWire } from "@heem/screens";
import { builtInAccents } from "@heem/ui";
import {
  assistantSettings,
  deviceList,
  followHousehold,
  lastPicked,
  overlayOnDefaults,
  type SavedSetting,
  type SaveOutcome,
  type SettingChange,
  type SettingsStore,
  type SettingValue,
  type SettledSettings,
  sayMoreSetting,
} from "./store";

/**
 * The value the page works with, from the one on the wire. The accent is one
 * word on the page, or its own colours: an object with `accent_name` on the
 * wire, and null for following the household. Undefined for a value the page
 * cannot show.
 */
export function fromWire(
  settingKey: string,
  value: unknown,
): SettingValue | undefined {
  if (assistantSettings.includes(settingKey) && value === null)
    return lastPicked;
  if (settingKey === sayMoreSetting) {
    // Null stands for no devices.
    const ids = value ?? [];
    return Array.isArray(ids) && ids.every((id) => typeof id === "string")
      ? deviceList(ids)
      : undefined;
  }
  if (settingKey !== "accent")
    return typeof value === "boolean" || typeof value === "string"
      ? value
      : undefined;
  if (value === null) return followHousehold;
  const stored = accentFromWire(value);
  if (stored?.name === "own")
    return stored.colours && { kind: "own_accent", colours: stored.colours };
  return builtInAccents.find((accent) => accent === stored?.name);
}

function toWire(settingKey: string, value: SettingValue): unknown {
  if (assistantSettings.includes(settingKey) && value === lastPicked)
    return null;
  if (typeof value === "object" && value.kind === "device_list")
    return value.device_ids;
  if (settingKey !== "accent") return value;
  if (value === followHousehold) return null;
  return accentToWire(
    typeof value === "object"
      ? { name: "own", colours: value.colours }
      : { name: String(value) },
  );
}

type DeviceOwner = Extract<SettingOwner, { type: "device" }>;
type PersonOwner = Extract<SettingOwner, { type: "person" }>;

/**
 * The person of this device, once a message names them. It never resolves on a
 * household device, which has none. Call it before the identity is asked.
 */
export function personOfDevice(bridge: Bridge): Promise<PersonOwner> {
  return new Promise((resolve) => {
    const known = (person: string | null | undefined) => {
      if (!person) return;
      for (const stop of stops) stop();
      resolve({ type: "person", person });
    };
    const stops = [
      bridge.on("session.welcome", (body) => known(body.person)),
      bridge.on("signin.granted", (body) => known(body.person)),
      bridge.on("device_copy.identity", (body) => known(body.person_id)),
    ];
  });
}

/**
 * The settings of one device, and the one setting here that is its person's.
 * `owner` is that device, or a promise of it for when the id is not known yet:
 * load and save wait for it, only its settings are read, and every save is made
 * for it. Without `person` the person's setting cannot be saved.
 */
export function bridgeSettingsStore(
  bridge: Bridge,
  device: DeviceOwner | Promise<DeviceOwner>,
  person?: Promise<PersonOwner>,
): SettingsStore {
  // A device's copy holds the settings of no other person than its own.
  const isShownHere = (
    owner: SettingOwner,
    settingKey: string,
    here: DeviceOwner,
  ) =>
    settingKey === sayMoreSetting
      ? owner.type === "person"
      : owner.type === "device" && owner.device === here.device;
  // The changes kept on the device, by setting key.
  const pending = new Map<string, SettingChange>();
  // The changes of a Save whose reply has not come yet, and what the server
  // settled for them meanwhile: a notice can come before the reply.
  const inflight = new Map<string, SettingChange>();
  const settledEarly = new Map<
    string,
    DeviceSettingsSaved["results"][number]["outcome"]
  >();

  async function read(): Promise<SavedSetting[]> {
    const owner = await device;
    const reply = await bridge.request("device_copy.settings_read", {});
    const { settings, waiting_changes } = reply.body as DeviceSettings;
    const saved: SavedSetting[] = [];
    for (const setting of settings) {
      if (!isShownHere(setting.owner, setting.setting_key, owner)) continue;
      const value = fromWire(setting.setting_key, setting.value);
      if (value === undefined) continue;
      saved.push({
        setting_key: setting.setting_key,
        value,
        version: setting.version,
      });
    }
    pending.clear();
    for (const kept of waiting_changes) {
      if (!isShownHere(kept.owner, kept.setting_key, owner)) continue;
      const value = fromWire(kept.setting_key, kept.value);
      if (value === undefined) continue;
      pending.set(kept.setting_key, {
        change: `waiting:${kept.setting_key}`,
        setting_key: kept.setting_key,
        value,
        based_on: kept.based_on_version,
      });
    }
    // A change kept on the device shows as the value, at the version the person saw.
    const shown = saved.map((setting) => {
      const kept = pending.get(setting.setting_key);
      return kept ? { ...setting, value: kept.value } : setting;
    });
    for (const kept of pending.values())
      if (!shown.some((setting) => setting.setting_key === kept.setting_key))
        shown.push({
          setting_key: kept.setting_key,
          value: kept.value,
          version: kept.based_on,
        });
    return overlayOnDefaults(shown);
  }

  /**
   * What a refused change of the household devices still asks for: the switches
   * the person changed, on top of the list that stands. The core works it out, so
   * its card says the same. Undefined: all of it stands already.
   */
  async function ownSwitches(): Promise<SettingValue | undefined> {
    const reply = await bridge.request("device_copy.sync_state_read", {});
    const { refused_changes } = reply.body as DeviceSyncState;
    const card = refused_changes.find(
      (kept) =>
        kept.setting_key === sayMoreSetting &&
        kept.setting_owner?.type === "person",
    );
    return card?.yours.type === "setting"
      ? fromWire(sayMoreSetting, card.yours.setting_value)
      : undefined;
  }

  return {
    load: read,
    waiting: () => [...pending.keys()],
    dismissRefused(settingKey) {
      void (async () => {
        const owner = await device;
        const reply = await bridge.request("device_copy.sync_state_read", {});
        const { refused_changes } = reply.body as DeviceSyncState;
        for (const kept of refused_changes) {
          if (kept.setting_key !== settingKey || !kept.setting_owner) continue;
          if (!isShownHere(kept.setting_owner, settingKey, owner)) continue;
          await bridge.request("device_copy.refused_change_dismiss", {
            change_id: kept.change_id,
          });
        }
      })().catch((error) =>
        console.warn("settings: a refused change was not dismissed", error),
      );
    },
    onSettled(listener) {
      return bridge.on("device_copy.settings_changed", (body) => {
        const { results } = body as DeviceSettingsChanged;
        const kept = new Map([...pending, ...inflight]);
        for (const { setting_key, outcome } of results)
          if (inflight.has(setting_key) && outcome.type !== "waiting")
            settledEarly.set(setting_key, outcome);
        const switchesRefused = results.some(
          ({ setting_key, outcome }) =>
            setting_key === sayMoreSetting && outcome.type === "stale",
        );
        void Promise.all([read(), switchesRefused ? ownSwitches() : undefined])
          .then(([saved, switches]) => {
            const settled: SettledSettings = {
              saved,
              waiting: [...pending.keys()],
              refused: [],
              denied: [],
            };
            for (const { setting_key, outcome } of results) {
              const change = kept.get(setting_key);
              if (!change || pending.has(setting_key)) continue;
              const ofSwitches = setting_key === sayMoreSetting;
              // Every switch the person changed stands already.
              if (outcome.type === "stale" && ofSwitches && !switches) continue;
              if (outcome.type === "stale")
                settled.refused.push({
                  change:
                    ofSwitches && switches
                      ? { ...change, value: switches }
                      : change,
                  current: fromWire(setting_key, outcome.current_value),
                  version: outcome.current_version,
                });
              else if (outcome.type === "denied") settled.denied.push(change);
            }
            listener(settled);
          })
          .catch(() => {});
      });
    },
    async save(changes: SettingChange[]) {
      const outcome: SaveOutcome = { applied: [], refused: [], denied: [] };
      if (changes.length === 0) return outcome;
      const owner = await device;
      // The person is known by then: their switches show only to them.
      const personOwner = changes.some((c) => c.setting_key === sayMoreSetting)
        ? await person
        : undefined;
      // One batch for the whole Save.
      let results: DeviceSettingsSaved["results"];
      settledEarly.clear();
      for (const change of changes) inflight.set(change.setting_key, change);
      try {
        const reply = await bridge.request("device_copy.settings_save", {
          changes: changes.map((change) => ({
            owner:
              change.setting_key === sayMoreSetting && personOwner
                ? personOwner
                : owner,
            setting_key: change.setting_key,
            value: toWire(change.setting_key, change.value),
            based_on_version: change.based_on,
          })),
        });
        results = (reply.body as DeviceSettingsSaved).results;
      } catch {
        outcome.unsent = changes.map((c) => c.change);
        return outcome;
      } finally {
        inflight.clear();
      }
      const unsent: string[] = [];
      for (const change of changes) {
        let result = results.find(
          (r) => r.setting_key === change.setting_key,
        )?.outcome;
        // A field that waited in the reply may have been settled by a notice already.
        if (result?.type === "waiting")
          result = settledEarly.get(change.setting_key) ?? result;
        if (result?.type === "waiting") pending.set(change.setting_key, change);
        else pending.delete(change.setting_key);
        if (!result) {
          unsent.push(change.change);
        } else if (result.type === "applied") {
          outcome.applied.push({
            change: change.change,
            setting_key: change.setting_key,
            value: change.value,
            version: result.version,
          });
        } else if (result.type === "waiting") {
          // Kept on the device and sent when the server can be reached: shown
          // as saved, at the version the person saw.
          outcome.applied.push({
            change: change.change,
            setting_key: change.setting_key,
            value: change.value,
            version: change.based_on,
          });
          outcome.waiting = [...(outcome.waiting ?? []), change.setting_key];
        } else if (result.type === "stale") {
          const current = fromWire(change.setting_key, result.current_value);
          let yours: SettingValue | undefined;
          if (change.setting_key === sayMoreSetting) {
            // Not known what is left of it: then nothing is offered to switch on.
            yours = await ownSwitches().catch(() => undefined);
            if (yours === undefined && current !== undefined) {
              outcome.applied.push({
                change: change.change,
                setting_key: change.setting_key,
                value: current,
                version: result.current_version,
              });
              continue;
            }
          }
          outcome.refused.push({
            change: change.change,
            yours,
            current,
            version: result.current_version,
          });
        } else if (result.type === "invalid") {
          // The core could not take it, such as a storage error: it stays
          // in the draft to try again.
          unsent.push(change.change);
        } else {
          outcome.denied.push(change.change);
        }
      }
      if (unsent.length > 0) outcome.unsent = unsent;
      return outcome;
    },
  };
}
