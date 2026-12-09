import { type DeviceSensitivity, type SpeechSettings, VOICES } from "./api";

/** What the page edits: the household settings and every device's own value. */
export type SpeechDraft = {
  settings: SpeechSettings;
  devices: DeviceSensitivity[];
};

/** Changes the text-to-speech provider; the voice goes back to its first voice. */
export function withTextToSpeech(
  settings: SpeechSettings,
  provider: string,
): SpeechSettings {
  const voice = VOICES[provider]?.[0]?.value ?? "";
  return { ...settings, textToSpeech: provider, voice };
}

/** Switches a device's own sensitivity on (at the household value) or off. */
export function withDeviceSensitivity(
  devices: DeviceSensitivity[],
  deviceName: string,
  wakeSensitivity: number | null,
): DeviceSensitivity[] {
  return devices.map((device) =>
    device.deviceName === deviceName ? { ...device, wakeSensitivity } : device,
  );
}

/** The devices whose own value differs from the saved one. */
export function changedDevices(
  saved: DeviceSensitivity[],
  draft: DeviceSensitivity[],
): DeviceSensitivity[] {
  return draft.filter((device) => {
    const before = saved.find((one) => one.deviceName === device.deviceName);
    return before?.wakeSensitivity !== device.wakeSensitivity;
  });
}

/** How many settings and devices differ from the saved ones. */
export function speechChangeCount(saved: SpeechDraft, draft: SpeechDraft) {
  const keys = Object.keys(saved.settings) as (keyof SpeechSettings)[];
  const settingChanges = keys.filter(
    (key) => saved.settings[key] !== draft.settings[key],
  ).length;
  return settingChanges + changedDevices(saved.devices, draft.devices).length;
}
