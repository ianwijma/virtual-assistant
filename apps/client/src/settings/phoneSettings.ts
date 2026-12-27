// The settings a phone or tablet keeps itself: when it hears the wake word, and
// whether an alarm rings through Do Not Disturb. The commands are those of
// apps/client/src-tauri/src/phone_voice.rs.

/** When the phone hears the wake word. Mirrors `PhoneListeningSetting`. */
export type PhoneListening = {
  whileAppOpen: boolean;
  whileAppClosed: boolean;
  whileLocked: boolean;
};

export interface PhoneSettingsApi {
  listening(): Promise<PhoneListening>;
  /** Rejects with a text, such as without a recorded voice. */
  chooseListening(setting: PhoneListening): Promise<void>;
  ringsThroughDoNotDisturb(): Promise<boolean>;
  /** Rejects with a text. */
  ringThroughDoNotDisturb(rings: boolean): Promise<void>;
  /** Android's page to allow it, unless the person did. */
  allowThroughDoNotDisturb(): void;
  /** Whether Android lets a ringing alarm show, with Stop and Snooze. */
  canShowAlarms(): Promise<boolean>;
  /** Android's page of this app, where notifications can be allowed. */
  openAppSettings(): void;
}

/** The commands of the phone app. */
export function tauriPhoneSettingsApi(): PhoneSettingsApi {
  const command = async <T>(name: string, given?: Record<string, unknown>) => {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(name, given);
  };
  return {
    listening: () => command("phone_listening_read"),
    chooseListening: (setting) =>
      command("phone_listening_choose", { setting }),
    ringsThroughDoNotDisturb: () =>
      command("phone_alarm_rings_through_do_not_disturb"),
    ringThroughDoNotDisturb: (rings) =>
      command("phone_alarm_ring_through_do_not_disturb", { rings }),
    allowThroughDoNotDisturb: () => {
      void command("open_do_not_disturb_settings").catch(() => {});
    },
    canShowAlarms: () => command("phone_alarm_can_show"),
    openAppSettings: () => {
      void command("open_app_settings").catch(() => {});
    },
  };
}

/** In memory, for a browser: a new phone. */
export function fakePhoneSettingsApi(
  start: PhoneListening = {
    whileAppOpen: true,
    whileAppClosed: false,
    whileLocked: false,
  },
): PhoneSettingsApi {
  let listening = start;
  let through = false;
  return {
    listening: async () => listening,
    chooseListening: async (setting) => {
      listening = setting;
    },
    ringsThroughDoNotDisturb: async () => through,
    ringThroughDoNotDisturb: async (rings) => {
      through = rings;
    },
    allowThroughDoNotDisturb: () => {},
    canShowAlarms: async () => true,
    openAppSettings: () => {},
  };
}

/** What the row of the Voice group says. Without a voice only the first counts. */
export function phoneListeningValue(
  setting: PhoneListening,
  voiceRecorded: boolean,
): string {
  const background =
    voiceRecorded && (setting.whileAppClosed || setting.whileLocked);
  return setting.whileAppOpen || background ? "On" : "Off";
}
