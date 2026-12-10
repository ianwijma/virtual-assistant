// The speech interface of the page. `createServerSpeechApi` speaks to the real
// server through Settings and the speech tests; the fake serves previews and tests.

import type { AudioFrame, Bridge, SettingValue } from "@heem/bridge";
import { ask } from "../assistants/ask";

/** A choice in a list: what is stored, and what the admin reads. */
export type SpeechChoice = { value: string; title: string };

/** The household's speech settings. An assistant's own language and voice win. */
export type SpeechSettings = {
  speechToText: string;
  textToSpeech: string;
  language: string;
  voice: string;
  /**
   * The household default, 0 to 1: the lowest match score that wakes the
   * assistant (decision 1279). Higher wakes less easily. Default 0.8.
   */
  wakeSensitivity: number;
};

/** A device's own threshold (same meaning); `null` follows the household default. */
export type DeviceSensitivity = {
  deviceId: string;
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

const DEFAULT_SETTINGS: SpeechSettings = {
  speechToText: "moonshine",
  textToSpeech: "piper",
  language: "en",
  voice: "ljspeech",
  wakeSensitivity: 0.8,
};

const NOT_ON_THE_SERVER = "Not on the server yet.";
// Sound from the server: mono 16-bit at 16 kHz (crates/protocol/src/audio.rs).
const SAMPLE_RATE = 16_000;

const SETTING_KEYS = {
  speechToText: "speech_provider",
  language: "speech_language",
  voice: "speech_voice",
  wakeSensitivity: "wake_word_threshold",
} as const;

const textOf = (values: SettingValue[], key: string) => {
  const value = values.find((one) => one.setting_key === key)?.value;
  return typeof value === "string" && value !== "" ? value : undefined;
};
const numberOf = (values: SettingValue[], key: string) => {
  const value = values.find((one) => one.setting_key === key)?.value;
  return typeof value === "number" ? value : undefined;
};

/** The text-to-speech provider whose voices hold the voice; the first one otherwise. */
function providerOfVoice(voice: string): string {
  const found = Object.keys(VOICES).find((provider) =>
    VOICES[provider]?.some((one) => one.value === voice),
  );
  return found ?? Object.keys(VOICES)[0] ?? "";
}

/** Plays the frames and resolves when the sound has ended. Resolves at once without Web Audio. */
async function playFrames(frames: AudioFrame[]): Promise<void> {
  const total = frames.reduce((sum, frame) => sum + frame.samples.length, 0);
  const Context =
    typeof window === "undefined" ? undefined : window.AudioContext;
  if (!Context || total === 0) return;
  const context = new Context();
  const buffer = context.createBuffer(1, total, SAMPLE_RATE);
  const channel = buffer.getChannelData(0);
  let at = 0;
  for (const frame of frames) {
    for (const sample of frame.samples) {
      channel[at] = sample / 32768;
      at += 1;
    }
  }
  const source = context.createBufferSource();
  source.buffer = buffer;
  source.connect(context.destination);
  await new Promise<void>((resolve) => {
    source.onended = () => resolve();
    source.start();
  });
  await context.close();
}

/** The speech settings on the real server, through the bridge. */
export function createServerSpeechApi(bridge: Bridge): SpeechApi {
  const readHousehold = async (): Promise<SpeechSettings> => {
    const answer = await ask(
      bridge,
      "settings.read",
      {
        owner: { type: "household" },
        setting_keys: Object.values(SETTING_KEYS),
      },
      "settings.values",
    );
    const voice = textOf(answer.values, SETTING_KEYS.voice);
    return {
      speechToText:
        textOf(answer.values, SETTING_KEYS.speechToText) ??
        DEFAULT_SETTINGS.speechToText,
      textToSpeech: providerOfVoice(voice ?? DEFAULT_SETTINGS.voice),
      language:
        textOf(answer.values, SETTING_KEYS.language) ??
        DEFAULT_SETTINGS.language,
      voice: voice ?? DEFAULT_SETTINGS.voice,
      wakeSensitivity:
        numberOf(answer.values, SETTING_KEYS.wakeSensitivity) ??
        DEFAULT_SETTINGS.wakeSensitivity,
    };
  };
  const write = async (
    owner: { type: "household" } | { type: "device"; device: string },
    values: SettingValue[],
  ) => {
    const answer = await ask(
      bridge,
      "settings.write",
      { owner, values },
      "settings.written",
    );
    if (answer.denied.length > 0) {
      throw new Error(`You may not change: ${answer.denied.join(", ")}.`);
    }
  };
  return {
    settings: readHousehold,
    // The text-to-speech provider has no setting of its own: the voice implies it.
    async saveSettings(settings) {
      await write({ type: "household" }, [
        {
          setting_key: SETTING_KEYS.speechToText,
          value: settings.speechToText,
        },
        { setting_key: SETTING_KEYS.language, value: settings.language },
        { setting_key: SETTING_KEYS.voice, value: settings.voice },
        {
          setting_key: SETTING_KEYS.wakeSensitivity,
          value: settings.wakeSensitivity,
        },
      ]);
      return { ...settings };
    },
    async devices() {
      const listed = await ask(bridge, "devices.list", {}, "devices.listed");
      return Promise.all(
        listed.devices
          .filter((one) => !one.revoked)
          .map(async (one) => {
            const answer = await ask(
              bridge,
              "settings.read",
              {
                owner: { type: "device", device: one.device },
                setting_keys: [SETTING_KEYS.wakeSensitivity],
              },
              "settings.values",
            );
            return {
              deviceId: one.device,
              deviceName: one.name,
              wakeSensitivity:
                numberOf(answer.values, SETTING_KEYS.wakeSensitivity) ?? null,
            };
          }),
      );
    },
    // A null value clears the device's own row (crates/core/src/settings/catalogue.rs).
    async saveDevice(device) {
      await write({ type: "device", device: device.deviceId }, [
        {
          setting_key: SETTING_KEYS.wakeSensitivity,
          value: device.wakeSensitivity,
        },
      ]);
      return { ...device };
    },
    async testSpeechToText(speechToText) {
      const answer = await ask(
        bridge,
        "speech.test_transcription",
        { provider_name: speechToText, language: "en" },
        "speech.transcription_tested",
      );
      if (!answer.works) throw new Error("The provider could not transcribe.");
      return answer.transcript;
    },
    async testVoice(voice, text) {
      const answer = await ask(
        bridge,
        "speech.test_voice",
        { voice_id: voice.voice, language: voice.language, sentence: text },
        "speech.voice_tested",
      );
      await playFrames(answer.frames);
    },
    // Gap: no message tests the wake word yet.
    testWakeWord: async () => {
      throw new Error(NOT_ON_THE_SERVER);
    },
  };
}

/** A fake that keeps the settings in memory. Defaults: Moonshine, Piper "ljspeech", threshold 0.8. */
export function createFakeSpeechApi(): SpeechApi {
  let saved: SpeechSettings = { ...DEFAULT_SETTINGS };
  const devices: DeviceSensitivity[] = [
    {
      deviceId: "device-1",
      deviceName: "Kitchen tablet",
      wakeSensitivity: null,
    },
    {
      deviceId: "device-2",
      deviceName: "Living room speaker",
      wakeSensitivity: 0.7,
    },
  ];
  return {
    settings: async () => ({ ...saved }),
    async saveSettings(settings) {
      saved = { ...settings };
      return { ...saved };
    },
    devices: async () => devices.map((device) => ({ ...device })),
    async saveDevice(device) {
      const existing = devices.find((one) => one.deviceId === device.deviceId);
      if (!existing) throw new Error(`No device ${device.deviceId}`);
      existing.wakeSensitivity = device.wakeSensitivity;
      return { ...existing };
    },
    testSpeechToText: async () => "What is the weather today?",
    testVoice: async () => {},
    // A high threshold wakes less easily: a test word scoring 0.7 wakes up to 0.7.
    testWakeWord: async (wakeSensitivity) => wakeSensitivity <= 0.7,
  };
}
