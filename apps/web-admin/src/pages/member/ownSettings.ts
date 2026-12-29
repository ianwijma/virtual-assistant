import type { SettingValue } from "@heem/bridge";
import { DIGEST_DEFAULTS, type DigestChoice } from "../../digest/DigestFields";

/**
 * The person-scope settings the own settings page shows: the switches and
 * choices the server keeps per person, with their defaults from the settings
 * design. Accent, quiet hours, morning time and how long a conversation is
 * remembered need their own controls and come later.
 */
export type OwnSettings = {
  approval_reminder_after_answers: boolean;
  approval_reminder_on_silence: boolean;
  notification_main_action: "open" | "acknowledge";
  chat_history_advanced_mode: boolean;
} & DigestChoice;

export const OWN_SETTING_DEFAULTS: OwnSettings = {
  approval_reminder_after_answers: true,
  approval_reminder_on_silence: true,
  notification_main_action: "open",
  chat_history_advanced_mode: false,
  ...DIGEST_DEFAULTS,
};

type Key = keyof OwnSettings;
const KEYS = Object.keys(OWN_SETTING_DEFAULTS) as Key[];

/** The page's values from what the server sent; a key it did not send keeps its default. */
export function ownSettingsOf(values: SettingValue[]): OwnSettings {
  const settings = { ...OWN_SETTING_DEFAULTS };
  for (const { setting_key, value } of values) {
    const key = setting_key as Key;
    if (!KEYS.includes(key)) continue;
    if (typeof value !== typeof OWN_SETTING_DEFAULTS[key]) continue;
    Object.assign(settings, { [key]: value });
  }
  return settings;
}

/**
 * What is saved after a write: the draft's values for the keys the server
 * wrote, the old values for the keys it refused, so those stay as changes.
 */
export function savedAfterWrite(
  saved: OwnSettings,
  draft: OwnSettings,
  denied: string[],
): OwnSettings {
  const next = { ...saved };
  for (const key of KEYS) {
    if (!denied.includes(key)) Object.assign(next, { [key]: draft[key] });
  }
  return next;
}

/** The values that differ from what is saved, to send with `settings.write`. */
export function changedSettings(
  saved: OwnSettings,
  draft: OwnSettings,
): SettingValue[] {
  return KEYS.filter((key) => saved[key] !== draft[key]).map((key) => ({
    setting_key: key,
    value: draft[key],
  }));
}
