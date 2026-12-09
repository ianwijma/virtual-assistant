// The speech settings are not in the protocol yet. They go through Settings
// once the server part exists; until then the page uses this fake.

/** A choice in a list: what is stored, and what the admin reads. */
export type SpeechChoice = { value: string; title: string };

/** The household's speech settings. An assistant's own language and voice win. */
export type SpeechSettings = {
  speechToText: string;
  textToSpeech: string;
  language: string;
  voice: string;
  /** The household default, 0 to 1; higher wakes more easily. */
  wakeSensitivity: number;
};

/** A device's own sensitivity; `null` follows the household default. */
export type DeviceSensitivity = {
  deviceName: string;
  wakeSensitivity: number | null;
};

export const SPEECH_TO_TEXT: readonly SpeechChoice[] = [
  { value: "moonshine", title: "Moonshine" },
  { value: "parakeet", title: "Parakeet" },
  { value: "deepgram", title: "Deepgram" },
];

export const TEXT_TO_SPEECH: readonly SpeechChoice[] = [
  { value: "piper", title: "Piper" },
  { value: "kokoro", title: "Kokoro" },
  { value: "elevenlabs", title: "ElevenLabs" },
  { value: "cartesia", title: "Cartesia" },
];

/** Only English exists in the first release. */
export const LANGUAGES: readonly SpeechChoice[] = [
  { value: "en", title: "English" },
];

/** The voices each text-to-speech provider offers (mock data). */
export const VOICES: Readonly<Record<string, readonly SpeechChoice[]>> = {
  piper: [
    { value: "ljspeech", title: "LJ Speech" },
    { value: "amy", title: "Amy" },
  ],
  kokoro: [
    { value: "heart", title: "Heart" },
    { value: "michael", title: "Michael" },
  ],
  elevenlabs: [{ value: "rachel", title: "Rachel" }],
  cartesia: [{ value: "sonic", title: "Sonic" }],
};

export interface SpeechApi {
  settings(): Promise<SpeechSettings>;
  saveSettings(settings: SpeechSettings): Promise<SpeechSettings>;
  devices(): Promise<DeviceSensitivity[]>;
  saveDevice(device: DeviceSensitivity): Promise<DeviceSensitivity>;
  /** Listens once with the chosen provider (saved or not) and returns what was heard. */
  testSpeechToText(speechToText: string): Promise<string>;
  /** Says the text with the chosen provider, voice and language (saved or not); resolves when done. */
  testVoice(
    voice: { textToSpeech: string; voice: string; language: string },
    text: string,
  ): Promise<void>;
  /** Waits for the wake word once; true when it woke. */
  testWakeWord(wakeSensitivity: number): Promise<boolean>;
}

/** A fake that keeps the settings in memory. Defaults: Moonshine, Piper "ljspeech". */
export function createFakeSpeechApi(): SpeechApi {
  let saved: SpeechSettings = {
    speechToText: "moonshine",
    textToSpeech: "piper",
    language: "en",
    voice: "ljspeech",
    wakeSensitivity: 0.5,
  };
  const devices: DeviceSensitivity[] = [
    { deviceName: "Kitchen tablet", wakeSensitivity: null },
    { deviceName: "Living room speaker", wakeSensitivity: 0.7 },
  ];
  return {
    settings: async () => ({ ...saved }),
    async saveSettings(settings) {
      saved = { ...settings };
      return { ...saved };
    },
    devices: async () => devices.map((device) => ({ ...device })),
    async saveDevice(device) {
      const existing = devices.find(
        (one) => one.deviceName === device.deviceName,
      );
      if (!existing) throw new Error(`No device ${device.deviceName}`);
      existing.wakeSensitivity = device.wakeSensitivity;
      return { ...existing };
    },
    testSpeechToText: async () => "What is the weather today?",
    testVoice: async () => {},
    testWakeWord: async (wakeSensitivity) => wakeSensitivity >= 0.3,
  };
}
