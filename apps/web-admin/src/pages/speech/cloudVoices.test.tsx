// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, CloudVoiceState } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createFakeAiProvidersApi } from "../ai/api";
import { AssistantPage } from "../assistants/AssistantPage";
import { createFakeAssistantsApi } from "../assistants/api";
import { createFakeSpeechApi, createServerSpeechApi } from "./api";
import { SpeechPage } from "./SpeechPage";

afterEach(cleanup);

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

const voice = (voice_id: string, name: string, provider_name: string) => ({
  voice_id,
  name,
  provider_name,
  language: "en",
  installed: true,
  favourite: false,
});

/** A server whose ElevenLabs answers a moment after it got the key `good`. */
function scriptedServer(storedVoice: string, first: CloudVoiceState) {
  const stored: Record<string, unknown> = {
    speech_to_text_provider: "local",
    text_to_speech_provider: "local",
    speech_voice: storedVoice,
  };
  let state = first;
  let waits = 0;
  const answers: Record<string, (body: never) => [string, unknown]> = {
    "settings.read": ({ setting_keys }: { setting_keys: string[] }) => [
      "settings.values",
      {
        values: setting_keys.map((setting_key) => ({
          setting_key,
          value: stored[setting_key] ?? null,
        })),
      },
    ],
    "settings.write": ({ values }) => {
      for (const one of values as { setting_key: string; value: unknown }[])
        stored[one.setting_key] = one.value;
      return ["settings.written", { denied: [] }];
    },
    "speech.list_voices": () => {
      const listed = {
        voices: [
          voice("en_US-ljspeech-medium", "ljspeech", "local"),
          ...(state === "ready"
            ? [voice("elevenlabs:sarah", "Sarah", "elevenlabs")]
            : []),
        ],
        cloud_providers: [
          {
            provider_name: "elevenlabs",
            key_secret_name: "elevenlabs_api_key",
            state,
          },
        ],
        transcription_providers: [],
      };
      if (state === "loading") {
        waits += 1;
        // The first time it is asked again, the answer does not come through.
        if (waits === 2) throw new Error("no answer");
        if (waits === 3) state = "ready";
      }
      return ["speech.voices_listed", listed];
    },
    "vault.set": (body) => {
      expect(body).toEqual({
        secret_name: "elevenlabs_api_key",
        secret_value: "good",
      });
      state = "loading";
      return ["vault.saved", {}];
    },
    "devices.list": () => ["devices.listed", { devices: [] }],
    "favourites.list": () => ["favourites.listed", { favourites: [] }],
  };
  const bridge = {
    async request(type: string, body: never) {
      const answer = answers[type];
      if (!answer) throw new Error(`No answer to ${type}`);
      const [answerType, answerBody] = answer(body);
      return { type: answerType, id: 1, body: answerBody };
    },
  } as unknown as Bridge;
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <SpeechPage speechApi={createServerSpeechApi(bridge)} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  return stored;
}

const NOTICE =
  "Everything the assistant says with this voice is sent to ElevenLabs.";

test("a key brings the company's voices, and a chosen one is saved with its company", async () => {
  const stored = scriptedServer("en_US-ljspeech-medium", "not_set_up");
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /ElevenLabs/ }));
  await user.type(screen.getByLabelText("Key"), "good");
  await user.click(screen.getByRole("button", { name: /Save/ }));
  // Its voices come a moment later, without a reload, also after a failed try.
  expect(
    await screen.findByText("1 voice", undefined, { timeout: 4500 }),
  ).toBeTruthy();
  expect(screen.queryByText(NOTICE)).toBeNull();

  await user.click(screen.getByLabelText("Household voice"));
  const [inSelector] = screen
    .getAllByRole("button", { name: /ElevenLabs/ })
    .filter((one) => one.textContent?.includes("In the cloud"));
  await user.click(inSelector as HTMLElement);
  await user.click(screen.getByText("Sarah"));
  expect(screen.getByText(NOTICE)).toBeTruthy();
  await user.click(screen.getByRole("button", { name: /Save/ }));
  await waitFor(() => expect(stored.speech_voice).toBe("elevenlabs:sarah"));
  expect(stored.text_to_speech_provider).toBe("elevenlabs");
}, 10_000);

test("an assistant without a voice of its own says where the household's voice sends the words", async () => {
  for (const member of [false, true]) {
    for (const company of [undefined, "elevenlabs"]) {
      const assistantsApi = createFakeAssistantsApi(company);
      const [assistant] = await assistantsApi.list();
      render(
        <ReducedMotionProvider reduced>
          <HeemIconProvider>
            <AssistantPage
              assistantsApi={assistantsApi}
              aiProvidersApi={createFakeAiProvidersApi()}
              speechApi={createFakeSpeechApi()}
              assistant={assistant ?? null}
              onSaved={() => {}}
              onRemoved={() => {}}
              member={member}
            />
          </HeemIconProvider>
        </ReducedMotionProvider>,
      );
      await screen.findByText("Wake phrases");
      if (company) expect(await screen.findByText(NOTICE)).toBeTruthy();
      else expect(screen.queryByText(NOTICE)).toBeNull();
      cleanup();
    }
  }
});

test("a chosen cloud voice that cannot speak says why and what speaks instead", async () => {
  const reasons: [string, CloudVoiceState, string][] = [
    ["elevenlabs:sarah", "not_set_up", "ElevenLabs has no key."],
    ["elevenlabs:sarah", "key_refused", "ElevenLabs refuses the key."],
    ["elevenlabs:sarah", "unreachable", "ElevenLabs cannot be reached now."],
    ["elevenlabs:gone", "ready", "ElevenLabs no longer has this voice."],
  ];
  for (const [voiceId, state, reason] of reasons) {
    scriptedServer(voiceId, state);
    expect(
      await screen.findByText(
        `${reason} The server's own voice speaks instead.`,
      ),
    ).toBeTruthy();
    expect(screen.getByText(NOTICE)).toBeTruthy();
    cleanup();
  }
});
