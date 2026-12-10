import type { DeviceSensitivity, SpeechSettings, SpeechVoice } from "./api";

/** What the page edits: the household settings and every device's own value. */
export type SpeechDraft = {
  settings: SpeechSettings;
  devices: DeviceSensitivity[];
};

/** Chooses the household voice; its provider is the voice's own. */
export function withVoice(
  settings: SpeechSettings,
  voice: SpeechVoice,
): SpeechSettings {
  return {
    ...settings,
    textToSpeech: voice.providerName,
    voice: voice.voiceId,
  };
}

/** Switches a device's own sensitivity on (at the household value) or off. */
export function withDeviceSensitivity(
  devices: DeviceSensitivity[],
  deviceId: string,
  wakeSensitivity: number | null,
): DeviceSensitivity[] {
  return devices.map((device) =>
    device.deviceId === deviceId ? { ...device, wakeSensitivity } : device,
  );
}

/** The devices whose own value differs from the saved one. */
export function changedDevices(
  saved: DeviceSensitivity[],
  draft: DeviceSensitivity[],
): DeviceSensitivity[] {
  return draft.filter((device) => {
    const before = saved.find((one) => one.deviceId === device.deviceId);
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
