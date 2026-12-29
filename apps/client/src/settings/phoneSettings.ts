// The settings a phone or tablet keeps itself: when it hears the wake word, and
// whether an alarm rings through Do Not Disturb.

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
