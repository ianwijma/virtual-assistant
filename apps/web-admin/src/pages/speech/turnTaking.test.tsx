// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, SettingValue } from "@heem/bridge";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createServerSpeechApi, withSpeechDefaults } from "./api";
import { SpeechPage } from "./SpeechPage";

afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

/** A server that keeps the household's settings, and refuses the denied keys. */
function server(denied: string[] = []) {
  const kept: Record<string, unknown> = {
    speech_to_text_provider: "local",
    speech_voice: "amy",
    wake_word_threshold: 0.7,
    keep_wrong_match_snippets: true,
  };
  const written: SettingValue[][] = [];
  const bridge = {
    async request(
      type: string,
      body: { setting_keys: string[]; values: SettingValue[] },
    ) {
      if (type === "settings.read") {
        const values = body.setting_keys
          .filter((key) => key in kept)
          .map((key) => ({ setting_key: key, value: kept[key] }));
        return { type: "settings.values", id: 1, body: { values } };
      }
      if (type === "settings.write") {
        written.push(body.values);
        for (const { setting_key, value } of body.values)
          if (!denied.includes(setting_key)) kept[setting_key] = value;
        return { type: "settings.written", id: 1, body: { denied } };
      }
      if (type === "devices.list")
        return { type: "devices.listed", id: 1, body: { devices: [] } };
      if (type === "favourites.list")
        return { type: "favourites.listed", id: 1, body: { favourites: [] } };
      return {
        type: "speech.voices_listed",
        id: 1,
        body: { voices: [], cloud_providers: [], transcription_providers: [] },
      };
    },
  } as unknown as Bridge;
  const speechApi = createServerSpeechApi(bridge);
  const open = () =>
    render(
      <HeemIconProvider>
        <SpeechPage speechApi={speechApi} />
      </HeemIconProvider>,
    );
  return { kept, written, speechApi, open };
}

test("the wake word slider is one minus the threshold, both ways", async () => {
  const { written, speechApi } = server();
  const settings = await speechApi.settings();
  expect(settings.wakeSensitivity).toBe(0.3);
  await speechApi.saveSettings(settings, { ...settings, wakeSensitivity: 0.4 });
  expect(written).toEqual([
    [{ setting_key: "wake_word_threshold", value: 0.6 }],
  ]);
});

test("a save sends only what was edited, over what another admin saved", async () => {
  const user = userEvent.setup();
  const { kept, written, open } = server();
  open();
  await user.click(await screen.findByRole("radio", { name: "Long" }));
  await user.click(screen.getByRole("button", { name: /Advanced settings/ }));
  const goesOn = screen.getByLabelText(/^Heem goes on after/);
  await user.clear(goesOn);
  await user.click(screen.getByRole("button", { name: "Save" }));
  screen.getByText("From 0.5 to 30 seconds.");
  expect(written).toEqual([]);

  // Meanwhile another admin changes another of the three numbers.
  kept.interruption_numbers = {
    interruption_pause_after_ms: 900,
    interruption_silence_reset_ms: 500,
    interruption_resume_after_ms: 4000,
  };
  await user.type(goesOn, "6");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(written).toEqual([
      [
        { setting_key: "turn_end_silence_ms", value: 1500 },
        {
          setting_key: "interruption_numbers",
          value: {
            interruption_pause_after_ms: 900,
            interruption_silence_reset_ms: 500,
            interruption_resume_after_ms: 6000,
          },
        },
      ],
    ]),
  );
  await waitFor(() =>
    expect(screen.getByLabelText(/^Heem stops talking after/)).toHaveProperty(
      "value",
      "0.9",
    ),
  );
  expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
});

test("what the server refuses is said at the setting, and stays a change", async () => {
  const user = userEvent.setup();
  const { open } = server(["turn_end_silence_ms"]);
  open();
  await user.click(await screen.findByRole("radio", { name: "Short" }));
  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("The server did not save this.");
  screen.getByText("1 change");
});

test("a default voice that nobody chose is not saved over another admin's", async () => {
  const { kept, written, speechApi } = server();
  delete kept.speech_voice;
  const saved = await speechApi.settings();
  const shown = withSpeechDefaults(saved);
  kept.speech_voice = "elevenlabs:rachel";
  const result = await speechApi.saveSettings(saved, {
    ...shown,
    turnEndMs: 1500,
  });
  expect(written).toEqual([
    [{ setting_key: "turn_end_silence_ms", value: 1500 }],
  ]);
  expect(result.now).toEqual({
    textToSpeech: "elevenlabs",
    voice: "elevenlabs:rachel",
  });

  // A server that still has none gets the default that was shown.
  delete kept.speech_voice;
  await speechApi.saveSettings(saved, shown);
  expect(written[1]).toEqual([
    { setting_key: "text_to_speech_provider", value: "local" },
    { setting_key: "speech_voice", value: "en_US-ljspeech-medium" },
  ]);
});

test("the slider and its line round like the summoning log", async () => {
  const { kept, open } = server();
  kept.wake_word_threshold = 0.731;
  open();
  const slider = await screen.findByRole("slider", {
    name: "Household sensitivity",
  });
  expect(slider.getAttribute("aria-valuetext")).toBe("26%");
  screen.getByText(/Wakes when it sounds 74% alike or more/);
});

test("an edit is there after the browser loaded the page again, and only that", async () => {
  const user = userEvent.setup();
  const { kept, open } = server();
  open();
  await user.click(await screen.findByRole("radio", { name: "Long" }));
  await user.click(screen.getByRole("button", { name: /Advanced settings/ }));
  const stops = screen.getByLabelText(/^Heem stops talking after/);
  await user.clear(stops);
  await user.type(stops, "1.2");
  // Meanwhile another admin changes another of the three numbers.
  kept.interruption_numbers = { interruption_resume_after_ms: 6000 };
  // The browser throws the page away: nothing of it runs any more.
  const stored = { ...sessionStorage };
  cleanup();
  for (const [key, value] of Object.entries(stored))
    sessionStorage.setItem(key, value);
  open();
  expect(
    (await screen.findByRole("radio", { name: "Long" })).getAttribute(
      "aria-checked",
    ),
  ).toBe("true");
  await user.click(screen.getByRole("button", { name: /Advanced settings/ }));
  const shownIn = (label: RegExp) =>
    (screen.getByLabelText(label) as HTMLInputElement).value;
  expect(shownIn(/^Heem stops talking after/)).toBe("1.2");
  expect(shownIn(/^Heem goes on after/)).toBe("6");
  screen.getByText("2 changes");
});
