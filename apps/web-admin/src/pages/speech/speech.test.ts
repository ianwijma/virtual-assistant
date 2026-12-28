import type { Bridge } from "@heem/bridge";
import { expect, test } from "vitest";
import {
  createFakeSpeechApi,
  createServerSpeechApi,
  withSpeechDefaults,
} from "./api";
import { createPreviewPlayer } from "./previewPlayer";
import { changedDevices, speechChangeCount, withVoice } from "./speechDraft";

test("a fresh server holds no providers or voice, so the shown defaults count as a change", async () => {
  const bridge = {
    async request(type: string) {
      if (type === "settings.read")
        return { type: "settings.values", id: 1, body: { values: [] } };
      return {
        type: "speech.voices_listed",
        id: 2,
        body: { voices: [], cloud_providers: [], transcription_providers: [] },
      };
    },
  } as unknown as Bridge;
  const stored = await createServerSpeechApi(bridge).settings();
  expect(stored.speechToText).toBe("");
  expect(stored.voice).toBe("");
  const shown = withSpeechDefaults(stored);
  expect(shown.voice).toBe("en_US-ljspeech-medium");
  expect(
    speechChangeCount(
      { settings: stored, devices: [] },
      { settings: shown, devices: [] },
    ),
  ).toBe(3);
});

test("choosing a voice takes its provider with it", async () => {
  const api = createFakeSpeechApi();
  const settings = await api.settings();
  const { voices } = await api.voiceList();
  const heart = voices.find((one) => one.voiceId === "heart");
  if (!heart) throw new Error("The fake has no voice heart.");
  const changed = withVoice(settings, heart);
  expect(changed.textToSpeech).toBe("kokoro");
  expect(changed.voice).toBe("heart");
});

test("a second preview stops the first, and the late audio of the first is dropped", async () => {
  const player = createPreviewPlayer();
  const played: string[] = [];
  let release: () => void = () => {};
  const late = new Promise<void>((resolve) => {
    release = resolve;
  });
  let firstSignal: AbortSignal | undefined;
  const first = player.start(async (signal) => {
    firstSignal = signal;
    await late; // the first request's audio arrives late
    if (!signal.aborted) played.push("first");
  });
  const second = player.start(async (signal) => {
    if (!signal.aborted) played.push("second");
  });
  expect(firstSignal?.aborted).toBe(true);
  release();
  await Promise.all([first, second]);
  expect(played).toEqual(["second"]);
});

test("saved settings and devices come back from the fake", async () => {
  const api = createFakeSpeechApi();
  const settings = await api.settings();
  await api.saveSettings(settings, { ...settings, wakeSensitivity: 0.8 });
  expect((await api.settings()).wakeSensitivity).toBe(0.8);

  const saved = await api.devices();
  const draft = saved.map((device) => ({ ...device, wakeSensitivity: 0.2 }));
  const changed = changedDevices(saved, draft);
  expect(changed.map((device) => device.deviceName)).toEqual([
    "Kitchen tablet",
    "Living room speaker",
  ]);
  for (const device of changed) await api.saveDevice(device);
  expect((await api.devices()).every((d) => d.wakeSensitivity === 0.2)).toBe(
    true,
  );
});
