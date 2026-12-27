import type { InterruptionTexts } from "../../turnTaking/turnTaking";
import { unsavedFields } from "../../typed/keptTyped";
import {
  type DeviceSensitivity,
  type SpeechSettings,
  type SpeechVoice,
  withSpeechDefaults,
} from "./api";

/** The name of the page's unsaved changes, kept for the tab. */
export const SPEECH_FORM = "panel/speech";

/** What the page edits: the household settings and every device's own value. */
export type SpeechDraft = {
  settings: SpeechSettings;
  devices: DeviceSensitivity[];
};

/** What of a draft is not saved. A key of a cloud voice company is never in it. */
export type UnsavedSpeech = {
  /** Of the interruption numbers only the edited ones, so the others stay the server's. */
  settings?: Partial<Omit<SpeechSettings, "interruption">> & {
    interruption?: Partial<InterruptionTexts>;
  };
  devices?: DeviceSensitivity[];
};

/** The draft of a page with nothing edited: the saved values, and the defaults of a fresh server. */
export function untouchedDraft(saved: SpeechDraft): SpeechDraft {
  return { ...saved, settings: withSpeechDefaults(saved.settings) };
}

/** What was edited and not saved; undefined when nothing was. */
export function unsavedSpeech(
  saved: SpeechDraft,
  draft: SpeechDraft,
): UnsavedSpeech | undefined {
  const edited = unsavedFields(untouchedDraft(saved).settings, draft.settings);
  const devices = changedDevices(saved.devices, draft.devices);
  if (!edited && devices.length === 0) return undefined;
  const settings = edited && {
    ...edited,
    interruption: unsavedFields(
      saved.settings.interruption,
      draft.settings.interruption,
    ),
  };
  return { settings, devices };
}

/** The saved values with the kept edits over them, for the devices there still are. */
export function draftWithKept(
  saved: SpeechDraft,
  kept: UnsavedSpeech | undefined,
): SpeechDraft {
  const { settings, devices } = untouchedDraft(saved);
  return {
    settings: {
      ...settings,
      ...kept?.settings,
      interruption: {
        ...settings.interruption,
        ...kept?.settings?.interruption,
      },
    },
    devices: devices.map((device) => {
      const edited = kept?.devices?.find(
        (one) => one.deviceId === device.deviceId,
      );
      return edited
        ? { ...device, wakeSensitivity: edited.wakeSensitivity }
        : device;
    }),
  };
}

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
  const settings = unsavedFields(saved.settings, draft.settings) ?? {};
  return (
    Object.keys(settings).length +
    changedDevices(saved.devices, draft.devices).length
  );
}
