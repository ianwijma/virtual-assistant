import type { Bridge, SettingsValues, SettingsWritten } from "@heem/bridge";
import { ask } from "./ask";

/** The value of one setting. Undefined when it is not set. */
export async function readSetting(
  bridge: Bridge,
  owner: object,
  settingKey: string,
): Promise<unknown> {
  const body = (await ask(
    bridge,
    "settings.read",
    { owner, setting_keys: [settingKey] } as never,
    "settings.values",
  )) as SettingsValues;
  return body.values.find((one) => one.setting_key === settingKey)?.value;
}

export async function writeSetting(
  bridge: Bridge,
  owner: object,
  settingKey: string,
  value: unknown,
): Promise<void> {
  const body = (await ask(
    bridge,
    "settings.write",
    { owner, values: [{ setting_key: settingKey, value }] } as never,
    "settings.written",
  )) as SettingsWritten;
  if (body.denied.length > 0) {
    throw new Error(`The server did not accept: ${body.denied.join(", ")}.`);
  }
}
