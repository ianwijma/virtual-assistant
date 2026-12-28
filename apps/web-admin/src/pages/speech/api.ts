// The speech interface of the page. `createServerSpeechApi` speaks to the real
// server through Settings and the speech tests; the fake serves previews and tests.

import type {
  AudioFrame,
  Bridge,
  ElevenLabsVoice,
  Favourite,
  ListedVoice,
  ParakeetState,
  SettingValue,
  WakeWordTested,
} from "@heem/bridge";
import { unlessLost } from "../../models/modelStates";
import {
  DEFAULT_TURN_END_MS,
  INTERRUPTION_KEY,
  type InterruptionTexts,
  interruptionTexts,
  interruptionToWire,
  TURN_END_KEY,
  withInterruptionEdits,
} from "../../turnTaking/turnTaking";
import { unsavedFields } from "../../typed/keptTyped";
import { ask } from "../assistants/ask";
import {
  type CloudCompany,
  companyOfVoice,
  type TranscriptionCompany,
} from "./cloudVoices";
import { sameFavourite } from "./favourites";

/** A choice in a list: what is stored, and what the admin reads. */
export type SpeechChoice = { value: string; title: string };

/** The household's speech settings. An assistant's own language and voice win. */
export type SpeechSettings = {
  speechToText: string;
  textToSpeech: string;
  language: string;
  voice: string;
  /**
   * The household default, 0 to 1: higher wakes more easily. The server keeps
   * the lowest match score that wakes, which is one minus this (decisions 1279
   * and 1653). Default 0.2, a score of 0.8.
   */
  wakeSensitivity: number;
  /** The silence that ends a person's turn, in milliseconds. */
  turnEndMs: number;
  /** When speech over an answer interrupts it, in seconds as typed. */
  interruption: InterruptionTexts;
  /** Whether a reported wrong voice match keeps its sound clip. */
  keepWrongMatchClips: boolean;
};

export type SpeechSettingName = keyof SpeechSettings;

/** What a save did. */
export type SpeechSaved = {
  /** The settings that the server did not take. */
  refused: SpeechSettingName[];
  /** Settings that are now something else than was shown: another admin changed them. */
  now: Partial<SpeechSettings>;
};

/** A device's own sensitivity (same meaning); `null` follows the household default. */
export type DeviceSensitivity = {
  deviceId: string;
  deviceName: string;
  wakeSensitivity: number | null;
};

/** The choice for the larger model on the server, which has a download of its own. */
export const PARAKEET = "parakeet";

export const SPEECH_TO_TEXT: readonly SpeechChoice[] = [
  // The values the server takes: crates/core/src/settings/catalogue.rs.
  { value: "local", title: "Moonshine, on this server" },
  { value: PARAKEET, title: "Parakeet, on this server" },
  { value: "elevenlabs", title: "ElevenLabs, in the cloud" },
  { value: "deepgram", title: "Deepgram, in the cloud" },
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

/** One voice the server offers, as `speech.list_voices` reports it. */
export type SpeechVoice = {
  voiceId: string;
  name: string;
  /** The text-to-speech provider the voice belongs to. */
  providerName: string;
  /** The language it speaks, for example `en`. */
  language: string;
  installed: boolean;
  downloadBytes?: number;
};

/** The voices an admin can choose, and the companies that offer cloud voices or write down speech. */
export type VoiceList = {
  voices: SpeechVoice[];
  companies: CloudCompany[];
  writers: TranscriptionCompany[];
  /** Parakeet on the server, while it is the saved choice. */
  parakeet?: ParakeetState;
};

export interface SpeechApi {
  voiceList(): Promise<VoiceList>;
  /** Keeps a company's key in the vault, in place of an earlier one. */
  saveCompanyKey(
    company: { providerName: string; keySecretName: string },
    key: string,
  ): Promise<void>;
  /** The voices and models the person who asks has starred. */
  favourites(): Promise<Favourite[]>;
  /** Stars a voice or a model; resolves with every favourite. */
  addFavourite(favourite: Favourite): Promise<Favourite[]>;
  /** Takes the star off; resolves with every favourite. */
  removeFavourite(favourite: Favourite): Promise<Favourite[]>;
  settings(): Promise<SpeechSettings>;
  /** Saves the settings that differ from the saved ones, and no others. */
  saveSettings(
    saved: SpeechSettings,
    settings: SpeechSettings,
  ): Promise<SpeechSaved>;
  devices(): Promise<DeviceSensitivity[]>;
  saveDevice(device: DeviceSensitivity): Promise<DeviceSensitivity>;
  /** Has the household's speech to text write down what the admin said; "" when it heard nothing. */
  testSpeechToText(frames: AudioFrame[]): Promise<string>;
  /** Says the text with the chosen provider, voice and language (saved or not); resolves when done. Aborting the signal stops the sound, or keeps it from starting. */
  testVoice(
    voice: {
      textToSpeech: string;
      voice: string;
      language: string;
      /** How a voice of ElevenLabs says it; left out, as it does by itself. */
      elevenLabsVoice?: ElevenLabsVoice;
    },
    text: string,
    signal?: AbortSignal,
  ): Promise<void>;
  /** Says a wake phrase with the household's voice; resolves with the spellings it was heard as that would not wake. */
  tryWakePhrase(phrase: string, language: string): Promise<string[]>;
  /** Whether what the admin said wakes an assistant, with this sensitivity (saved or not). */
  testWakeWord(
    frames: AudioFrame[],
    wakeSensitivity: number,
  ): Promise<WakeWordTested>;
  /** Tells each time the connection is lost. Gives a function that stops it. */
  onConnectionLost(tell: () => void): () => void;
}

/** How long a test of what the admin said may take: a little longer than the server's own limit. */
const LISTENING_TEST_MS = 25_000;

/** The one provider value the server accepts for each side. */
const LOCAL_PROVIDER = "local";

const DEFAULT_SETTINGS: SpeechSettings = {
  speechToText: LOCAL_PROVIDER,
  textToSpeech: "piper",
  language: "en",
  voice: "en_US-ljspeech-medium",
  wakeSensitivity: 0.2,
  turnEndMs: DEFAULT_TURN_END_MS,
  interruption: interruptionTexts(undefined),
  // The server sends what holds, also while it was never set.
  keepWrongMatchClips: true,
};

/** Sensitivity to the lowest score that wakes, and back: one minus the other. */
const turnedAround = (value: number) => Math.round((1 - value) * 1e4) / 1e4;

/** Shows the default for a provider or voice the server does not hold yet, so Save stores it. */
export function withSpeechDefaults(settings: SpeechSettings): SpeechSettings {
  return {
    ...settings,
    speechToText: settings.speechToText || DEFAULT_SETTINGS.speechToText,
    textToSpeech: settings.textToSpeech || DEFAULT_SETTINGS.textToSpeech,
    voice: settings.voice || DEFAULT_SETTINGS.voice,
  };
}

/** The settings where the page shows a default that nobody chose or saved. */
function untouchedDefaults(saved: SpeechSettings, settings: SpeechSettings) {
  // The provider belongs to the voice: it is a default only together with it.
  const isVoiceDefault =
    saved.voice === "" && settings.voice === DEFAULT_SETTINGS.voice;
  return [
    ...(saved.speechToText === "" ? (["speechToText"] as const) : []),
    ...(isVoiceDefault ? (["textToSpeech", "voice"] as const) : []),
  ].filter((name) => settings[name] === DEFAULT_SETTINGS[name]);
}

// The assistant's speech: mono 16-bit at 24 kHz (crates/protocol/src/audio.rs).
const SPEECH_SAMPLE_RATE = 24_000;

const SETTING_KEYS = {
  speechToText: "speech_to_text_provider",
  textToSpeech: "text_to_speech_provider",
  language: "speech_language",
  voice: "speech_voice",
  wakeSensitivity: "wake_word_threshold",
  turnEndMs: TURN_END_KEY,
  interruption: INTERRUPTION_KEY,
  keepWrongMatchClips: "keep_wrong_match_snippets",
} as const satisfies Record<SpeechSettingName, string>;

const keptValue = (values: SettingValue[], key: string): unknown =>
  values.find((one) => one.setting_key === key)?.value;
const textOf = (values: SettingValue[], key: string) => {
  const value = keptValue(values, key);
  return typeof value === "string" && value !== "" ? value : undefined;
};
const numberOf = (values: SettingValue[], key: string) => {
  const value = keptValue(values, key);
  return typeof value === "number" ? value : undefined;
};
/** The sensitivity the server holds, if any. */
const sensitivityOf = (values: SettingValue[]) => {
  const threshold = numberOf(values, SETTING_KEYS.wakeSensitivity);
  return threshold === undefined ? undefined : turnedAround(threshold);
};

const toVoice = (one: ListedVoice): SpeechVoice => ({
  voiceId: one.voice_id,
  name: one.name,
  providerName: one.provider_name,
  language: one.language,
  installed: one.installed,
  downloadBytes: one.download_bytes,
});

/** The text-to-speech provider that owns the voice; the default one when no listed voice is it. */
export function providerOfVoice(
  voices: readonly SpeechVoice[],
  voiceId: string,
): string {
  return (
    // A cloud voice names its company, also when it is not listed now.
    companyOfVoice(voiceId) ??
    voices.find((one) => one.voiceId === voiceId)?.providerName ??
    DEFAULT_SETTINGS.textToSpeech
  );
}

/** Plays the frames and resolves when the sound has ended. Resolves at once without Web Audio. */
async function playFrames(
  frames: AudioFrame[],
  signal?: AbortSignal,
): Promise<void> {
  if (signal?.aborted) return;
  const total = frames.reduce((sum, frame) => sum + frame.samples.length, 0);
  const Context =
    typeof window === "undefined" ? undefined : window.AudioContext;
  if (!Context || total === 0) return;
  const context = new Context();
  const buffer = context.createBuffer(1, total, SPEECH_SAMPLE_RATE);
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
    signal?.addEventListener("abort", () => source.stop(), { once: true });
    source.start();
  });
  await context.close();
}

/** The speech settings on the real server, through the bridge. */
export function createServerSpeechApi(bridge: Bridge): SpeechApi {
  const voiceList = async (): Promise<VoiceList> => {
    const listed = await ask(
      bridge,
      "speech.list_voices",
      {},
      "speech.voices_listed",
    );
    return {
      voices: listed.voices.map(toVoice),
      companies: listed.cloud_providers.map((one) => ({
        providerName: one.provider_name,
        keySecretName: one.key_secret_name,
        state: one.state,
      })),
      writers: listed.transcription_providers.map((one) => ({
        providerName: one.provider_name,
        keySecretName: one.key_secret_name,
        hasKey: one.has_key,
      })),
      parakeet: listed.parakeet,
    };
  };
  const readHousehold = async (): Promise<SpeechSettings> => {
    const [answer, { voices }] = await Promise.all([
      ask(
        bridge,
        "settings.read",
        {
          owner: { type: "household" },
          setting_keys: Object.values(SETTING_KEYS),
        },
        "settings.values",
      ),
      voiceList(),
    ]);
    const voice = textOf(answer.values, SETTING_KEYS.voice);
    // What the server holds: a provider or voice that is not set stays "".
    return {
      speechToText: textOf(answer.values, SETTING_KEYS.speechToText) ?? "",
      textToSpeech: voice ? providerOfVoice(voices, voice) : "",
      language:
        textOf(answer.values, SETTING_KEYS.language) ??
        DEFAULT_SETTINGS.language,
      voice: voice ?? "",
      wakeSensitivity:
        sensitivityOf(answer.values) ?? DEFAULT_SETTINGS.wakeSensitivity,
      turnEndMs:
        numberOf(answer.values, SETTING_KEYS.turnEndMs) ??
        DEFAULT_SETTINGS.turnEndMs,
      interruption: interruptionTexts(
        keptValue(answer.values, SETTING_KEYS.interruption),
      ),
      keepWrongMatchClips:
        keptValue(answer.values, SETTING_KEYS.keepWrongMatchClips) !== false,
    };
  };
  /** Writes the values and gives the keys that were not taken. */
  const write = async (
    owner: { type: "household" } | { type: "device"; device: string },
    values: SettingValue[],
  ) =>
    (await ask(bridge, "settings.write", { owner, values }, "settings.written"))
      .denied;
  return {
    voiceList,
    async saveCompanyKey(company, key) {
      await ask(
        bridge,
        "vault.set",
        { secret_name: company.keySecretName, secret_value: key.trim() },
        "vault.saved",
      );
    },
    favourites: async () =>
      (await ask(bridge, "favourites.list", {}, "favourites.listed"))
        .favourites,
    addFavourite: async (favourite) =>
      (await ask(bridge, "favourites.add", { favourite }, "favourites.listed"))
        .favourites,
    removeFavourite: async (favourite) =>
      (
        await ask(
          bridge,
          "favourites.remove",
          { favourite },
          "favourites.listed",
        )
      ).favourites,
    settings: readHousehold,
    // A voice that runs on this server has the provider `local`; a cloud voice its company.
    async saveSettings(saved, settings) {
      let edited = Object.keys(
        unsavedFields(saved, settings) ?? {},
      ) as SpeechSettingName[];
      let { interruption } = settings;
      const now: Partial<SpeechSettings> = {};
      const defaults = untouchedDefaults(saved, settings);
      if (edited.includes("interruption") || defaults.length > 0) {
        const held = await readHousehold();
        if (edited.includes("interruption")) {
          interruption = withInterruptionEdits(
            saved.interruption,
            interruption,
            held.interruption,
          );
          now.interruption = interruption;
        }
        // A default is only for a server that still has none.
        const taken = defaults.filter((name) => held[name] !== "");
        for (const name of taken) now[name] = held[name];
        edited = edited.filter((name) => !taken.some((one) => one === name));
      }
      if (edited.length === 0) return { refused: [], now };
      const wireValue = (name: SpeechSettingName): unknown => {
        if (name === "textToSpeech")
          return companyOfVoice(settings.voice) ?? LOCAL_PROVIDER;
        if (name === "wakeSensitivity")
          return turnedAround(settings.wakeSensitivity);
        if (name === "interruption") return interruptionToWire(interruption);
        return settings[name];
      };
      const denied = await write(
        { type: "household" },
        edited.map((name) => ({
          setting_key: SETTING_KEYS[name],
          value: wireValue(name),
        })),
      );
      const refused = edited.filter((name) =>
        denied.includes(SETTING_KEYS[name]),
      );
      if (refused.includes("interruption")) delete now.interruption;
      return { refused, now };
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
              wakeSensitivity: sensitivityOf(answer.values) ?? null,
            };
          }),
      );
    },
    // A null value clears the device's own row (crates/core/src/settings/catalogue.rs).
    async saveDevice(device) {
      const denied = await write({ type: "device", device: device.deviceId }, [
        {
          setting_key: SETTING_KEYS.wakeSensitivity,
          value:
            device.wakeSensitivity === null
              ? null
              : turnedAround(device.wakeSensitivity),
        },
      ]);
      if (denied.length > 0) {
        throw new Error(
          `The server did not save the sensitivity of ${device.deviceName}.`,
        );
      }
      return { ...device };
    },
    async testSpeechToText(frames) {
      const answer = await unlessLost(
        bridge,
        () =>
          ask(
            bridge,
            "speech.test_transcription",
            { language: "en", frames },
            "speech.transcription_tested",
          ),
        LISTENING_TEST_MS,
      );
      return answer.transcript.trim();
    },
    async testVoice(voice, text, signal) {
      const answer = await ask(
        bridge,
        "speech.test_voice",
        {
          voice_id: voice.voice,
          language: voice.language,
          sentence: text,
          ...(voice.elevenLabsVoice
            ? { elevenlabs_voice: voice.elevenLabsVoice }
            : {}),
        },
        "speech.voice_tested",
      );
      // Audio of an older request that arrives after a newer one began is dropped.
      await playFrames(answer.frames, signal);
    },
    async tryWakePhrase(phrase, language) {
      const answer = await ask(
        bridge,
        "speech.try_wake_phrase",
        { phrase, language },
        "speech.wake_phrase_tried",
      );
      return answer.suggested_spellings;
    },
    testWakeWord: (frames, wakeSensitivity) =>
      unlessLost(
        bridge,
        () =>
          ask(
            bridge,
            "speech.test_wake_word",
            {
              language: "en",
              frames,
              needed_score: turnedAround(wakeSensitivity),
            },
            "speech.wake_word_tested",
          ),
        LISTENING_TEST_MS,
      ),
    onConnectionLost(tell) {
      // A message kept from before is handed over inside `on`: not a new loss.
      let armed = false;
      const stop = bridge.on("session.connect_failed", () => {
        if (armed) tell();
      });
      armed = true;
      return stop;
    },
  };
}

/** The voices of the fake: a few of each provider, all installed. */
const FAKE_VOICES: readonly SpeechVoice[] = [
  {
    voiceId: "en_US-ljspeech-medium",
    name: "ljspeech",
    providerName: "piper",
  },
  { voiceId: "amy", name: "Amy", providerName: "piper" },
  { voiceId: "heart", name: "Heart", providerName: "kokoro" },
  { voiceId: "michael", name: "Michael", providerName: "kokoro" },
  {
    voiceId: "elevenlabs:rachel",
    name: "Rachel",
    providerName: "elevenlabs",
  },
  { voiceId: "cartesia:sonic", name: "Sonic", providerName: "cartesia" },
].map((voice) => ({ ...voice, language: "en", installed: true }));

/** Both companies, with the state each has. The fake starts with both set up. */
const fakeCompanies = (state: CloudCompany["state"]): CloudCompany[] =>
  ["elevenlabs", "cartesia"].map((providerName) => ({
    providerName,
    keySecretName: `${providerName}_api_key`,
    state,
  }));

/** A fake that keeps the settings and favourites in memory. Defaults: `local` speech to text, Piper "en_US-ljspeech-medium", sensitivity 0.2. */
export function createFakeSpeechApi(
  companies: CloudCompany[] = fakeCompanies("ready"),
): SpeechApi {
  let saved: SpeechSettings = { ...DEFAULT_SETTINGS };
  let listed = companies;
  const savedKeys = new Set<string>();
  let favourites: Favourite[] = [{ type: "voice", voice_id: "heart" }];
  const devices: DeviceSensitivity[] = [
    {
      deviceId: "device-1",
      deviceName: "Kitchen tablet",
      wakeSensitivity: null,
    },
    {
      deviceId: "device-2",
      deviceName: "Living room speaker",
      wakeSensitivity: 0.3,
    },
  ];
  return {
    voiceList: async () => ({
      // A company that is not set up lists no voices.
      voices: FAKE_VOICES.filter((voice) =>
        listed.every(
          (one) =>
            one.providerName !== voice.providerName || one.state === "ready",
        ),
      ).map((voice) => ({ ...voice })),
      companies: listed.map((one) => ({ ...one })),
      writers: ["elevenlabs", "deepgram"].map((providerName) => ({
        providerName,
        keySecretName: `${providerName}_api_key`,
        hasKey:
          savedKeys.has(providerName) ||
          listed.some(
            (one) =>
              one.providerName === providerName && one.state !== "not_set_up",
          ),
      })),
    }),
    async saveCompanyKey(company) {
      savedKeys.add(company.providerName);
      listed = listed.map((one) =>
        one.providerName === company.providerName
          ? { ...one, state: "ready" }
          : one,
      );
    },
    favourites: async () => [...favourites],
    async addFavourite(favourite) {
      if (!favourites.some((one) => sameFavourite(one, favourite))) {
        favourites = [...favourites, favourite];
      }
      return [...favourites];
    },
    async removeFavourite(favourite) {
      favourites = favourites.filter((one) => !sameFavourite(one, favourite));
      return [...favourites];
    },
    settings: async () => ({ ...saved }),
    async saveSettings(_, settings) {
      saved = { ...settings };
      return { refused: [], now: {} };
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
    tryWakePhrase: async (phrase) =>
      phrase.toLowerCase() === "hey cheese" ? ["hey chef"] : [],
    // What is said scores 0.7, so it wakes from a sensitivity of 0.3.
    testWakeWord: async (_, wakeSensitivity) => ({
      transcript: "Hey, chef.",
      closest: {
        phrase: "Hey Jeff",
        score: 0.7,
        wakes: wakeSensitivity >= 0.3,
      },
    }),
    onConnectionLost: () => () => {},
  };
}
