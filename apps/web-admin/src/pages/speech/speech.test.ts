import { expect, test } from "vitest";
import { createFakeSpeechApi } from "./api";
import { changedDevices, withVoice } from "./speechDraft";

test("choosing a voice takes its provider with it", async () => {
  const api = createFakeSpeechApi();
  const settings = await api.settings();
  const heart = (await api.voices()).find((one) => one.voiceId === "heart");
  if (!heart) throw new Error("The fake has no voice heart.");
  const changed = withVoice(settings, heart);
  expect(changed.textToSpeech).toBe("kokoro");
  expect(changed.voice).toBe("heart");
});

test("saved settings and devices come back from the fake", async () => {
  const api = createFakeSpeechApi();
  const settings = await api.settings();
  await api.saveSettings({ ...settings, wakeSensitivity: 0.8 });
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
