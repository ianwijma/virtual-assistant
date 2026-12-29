// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import {
  createFakeAiProvidersApi,
  createServerAiProvidersApi,
} from "../ai/api";
import { createFakeSpeechApi, createServerSpeechApi } from "../speech/api";
import { AssistantPage } from "./AssistantPage";
import { AssistantsSection } from "./AssistantsSection";
import {
  createFakeAssistantsApi,
  createServerAssistantsApi,
  LAST_ASSISTANT,
} from "./api";
import { draftProblem, newAssistantDraft } from "./assistantDraft";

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

type Sent = { type: string; body: Record<string, unknown> };

/** A scripted server: keeps the assistants in memory and records every request. */
function scriptedBridge() {
  const sent: Sent[] = [];
  let nextId = 2;
  let nextEnvelope = 1;
  const records = new Map<string, Record<string, unknown>>([
    [
      "a1",
      {
        assistant: "a1",
        name: "Heem",
        language: "en",
        serves_guests: false,
        owner: { type: "household" },
        shared_with_household: true,
        provider_name: "openrouter",
        model_name: "",
        modules: { type: "all" },
        wake_phrases: [{ spellings: ["Hey Heem"] }],
        figure: { figure_id: "butterfly", choices: {} },
        devices: { type: "all" },
      },
    ],
  ]);
  const answer = (type: string, body: Record<string, unknown>) => ({
    type,
    id: nextEnvelope++,
    body,
  });
  const bridge = {
    async request(type: string, body: Record<string, unknown>) {
      sent.push({ type, body });
      switch (type) {
        case "assistants.list":
          return answer("assistants.listed", {
            assistants: [...records.values()],
          });
        case "assistants.create": {
          const id = `a${nextId++}`;
          const record = { ...(body.draft as object), assistant: id };
          records.set(id, record);
          return answer("assistants.created", { assistant: record });
        }
        case "assistants.change": {
          const id = body.assistant as string;
          const record = { ...(body.draft as object), assistant: id };
          records.set(id, record);
          return answer("assistants.changed", { assistant: record });
        }
        case "assistants.assign": {
          const id = body.assistant as string;
          const record = {
            ...records.get(id),
            owner: body.owner,
            devices: body.devices,
          };
          records.set(id, record);
          return answer("assistants.changed", { assistant: record });
        }
        case "modules.list":
          return answer("modules.listed", {
            modules: [{ module_name: "timers" }, { module_name: "lists" }],
          });
        case "people.list":
          return answer("people.listed", {
            people: [{ person: "p1", email: "ana@example.com", role: "admin" }],
          });
        case "devices.list":
          return answer("devices.listed", {
            devices: [
              { device: "d1", name: "Kitchen tablet", revoked: false },
              { device: "d2", name: "Old phone", revoked: true },
            ],
          });
        case "ai_providers.list":
          return answer("ai_providers.listed", {
            providers: [
              { provider_name: "openrouter", needs_key: true, state: "ready" },
              { provider_name: "ollama", needs_key: false, state: "ready" },
            ],
          });
        case "speech.list_voices":
          return answer("speech.voices_listed", {
            voices: [
              { voice_id: "ljspeech", name: "LJ Speech" },
              { voice_id: "amy", name: "Amy" },
            ].map((voice) => ({
              ...voice,
              provider_name: "piper",
              language: "en",
              installed: true,
              favourite: false,
            })),
            cloud_providers: [],
            transcription_providers: [],
          });
        case "ai_providers.list_models":
          return answer("ai_providers.models_listed", {
            provider_name: body.provider_name,
            models: [
              { model_name: "llama3.2", display_name: "llama3.2" },
              { model_name: "qwen3:8b", display_name: "qwen3:8b" },
            ].map((model) => ({ ...model, favourite: false })),
          });
        case "favourites.list":
          return answer("favourites.listed", { favourites: [] });
        case "settings.read":
          return answer("settings.values", {
            owner: body.owner,
            values: [{ setting_key: "speech_voice", value: "ljspeech" }],
          });
        default:
          throw new Error(`Unscripted request ${type}`);
      }
    },
  } as unknown as Bridge;
  return { bridge, sent };
}

// Done when: against the server's messages, an admin adds an assistant, gives
// it a module, makes it a person's, and changes its provider and voice.
test("an admin adds an assistant, gives it a module, a person, a provider and a voice", async () => {
  const { bridge, sent } = scriptedBridge();
  const user = userEvent.setup();

  render(
    <ReducedMotionProvider reduced>
      <AssistantsSection
        assistantsApi={createServerAssistantsApi(bridge)}
        aiProvidersApi={createServerAiProvidersApi(bridge)}
        speechApi={createServerSpeechApi(bridge)}
      />
    </ReducedMotionProvider>,
  );

  // Add an assistant, name it, give it the bee and the timers module, save.
  await user.click(
    await screen.findByRole("button", { name: "Add an assistant" }),
  );
  await user.type(
    await screen.findByRole("textbox", { name: /^Name/ }),
    "Juno",
  );
  const figure = screen.getByRole("combobox", { name: /^Figure/ });
  expect(figure.textContent).toContain("Butterfly");
  await user.click(figure);
  await user.click(await screen.findByRole("option", { name: "Bee" }));
  await user.click(screen.getByRole("switch", { name: "Timers" }));
  await user.click(screen.getByRole("button", { name: "Save" }));

  await waitFor(() =>
    expect(sent.some((one) => one.type === "assistants.create")).toBe(true),
  );
  const create = sent.find((one) => one.type === "assistants.create");
  expect(create?.body.draft).toMatchObject({
    name: "Juno",
    figure: { figure_id: "bee", choices: {} },
    modules: { type: "named", module_names: ["timers"] },
    owner: { type: "household" },
    devices: { type: "all" },
  });

  // Make it Ana's, change provider and voice, save.
  const provider = await screen.findByRole("combobox", { name: /^Provider/ });
  await user.click(screen.getByRole("combobox", { name: /^Belongs to/ }));
  await user.click(
    await screen.findByRole("option", { name: "ana@example.com" }),
  );
  await user.click(provider);
  await user.click(await screen.findByRole("option", { name: "Ollama" }));
  // A changed provider has no model until one of its own is chosen.
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(
    await screen.findByText("Choose a model of the new provider."),
  ).toBeTruthy();
  expect(sent.some((one) => one.type === "assistants.change")).toBe(false);
  await user.click(screen.getByRole("button", { name: /^Model/ }));
  const models = await screen.findByRole("dialog", { name: "Choose a model" });
  await user.click(within(models).getByText("Ollama"));
  await user.click(await within(models).findByText("llama3.2"));
  await user.click(screen.getByRole("button", { name: /^Voice/ }));
  const voices = await screen.findByRole("dialog", { name: "Choose a voice" });
  await user.click(within(voices).getByText("Piper"));
  await user.click(await within(voices).findByText("Amy"));
  await user.click(screen.getByRole("button", { name: "Save" }));

  await waitFor(() =>
    expect(sent.some((one) => one.type === "assistants.assign")).toBe(true),
  );
  const change = sent.find((one) => one.type === "assistants.change");
  expect(change?.body.assistant).toBe("a2");
  expect(change?.body.draft).toMatchObject({
    provider_name: "ollama",
    model_name: "llama3.2",
    voice_id: "amy",
  });
  const assign = sent.find((one) => one.type === "assistants.assign");
  expect(assign?.body).toMatchObject({
    assistant: "a2",
    owner: { type: "person", person: "p1" },
    devices: { type: "all" },
  });
});

test("an admin sets how strict it is in recognising a voice, and an untouched one is left out", async () => {
  const { bridge, sent } = scriptedBridge();
  const user = userEvent.setup();
  render(
    <ReducedMotionProvider reduced>
      <AssistantsSection
        assistantsApi={createServerAssistantsApi(bridge)}
        aiProvidersApi={createServerAiProvidersApi(bridge)}
        speechApi={createServerSpeechApi(bridge)}
        initialChosenId="a1"
      />
    </ReducedMotionProvider>,
  );
  const saved = async (count: number) => {
    await user.click(screen.getByRole("button", { name: "Save" }));
    const changes = () =>
      sent.filter((one) => one.type === "assistants.change");
    await waitFor(() => expect(changes()).toHaveLength(count));
    return changes().at(-1)?.body.draft;
  };
  await user.type(await screen.findByRole("textbox", { name: /^Name/ }), "x");
  expect(await saved(1)).not.toHaveProperty("strictness_percent");

  const slider = screen.getByRole("slider", { name: "How strict" });
  expect(slider).toHaveProperty("value", "60");
  fireEvent.change(slider, { target: { value: "75" } });
  expect(await saved(2)).toMatchObject({ strictness_percent: 75 });
});

test("an admin sets how a voice of ElevenLabs speaks, and hears it before saving", async () => {
  const assistantsApi = createFakeAssistantsApi();
  const [heem] = await assistantsApi.list();
  const assistant = { ...heem, voice: "elevenlabs:abc" };
  const speechApi = createFakeSpeechApi();
  const tested = vi.spyOn(speechApi, "testVoice");
  const updated = vi.spyOn(assistantsApi, "update");
  const user = userEvent.setup();
  render(
    <ReducedMotionProvider reduced>
      <AssistantPage
        assistantsApi={assistantsApi}
        aiProvidersApi={createFakeAiProvidersApi()}
        speechApi={speechApi}
        assistant={assistant}
        onSaved={() => {}}
        onRemoved={() => {}}
      />
    </ReducedMotionProvider>,
  );
  const model = await screen.findByRole("combobox", { name: /^Voice model/ });
  expect(model.textContent).toContain("v4 Turbo");
  await user.click(model);
  await user.click(await screen.findByRole("option", { name: "v4" }));
  // Until a slider is moved the voice has its own values.
  expect(screen.getAllByText("Own")).toHaveLength(2);
  fireEvent.change(screen.getByRole("slider", { name: "Stability" }), {
    target: { value: "20" },
  });
  // The other slider was not moved, so it is not stored.
  const elevenLabsVoice = { model_name: "eleven_v4", stability_percent: 20 };

  await user.click(screen.getByRole("button", { name: /^Voice(?! model)/ }));
  const voices = await screen.findByRole("dialog", { name: "Choose a voice" });
  await user.click(within(voices).getByText("Piper"));
  const [preview] = await within(voices).findAllByRole("button", {
    name: /^Play /,
  });
  await user.click(preview as HTMLElement);
  expect(tested.mock.calls[0]?.[0].elevenLabsVoice).toEqual(elevenLabsVoice);
  await user.keyboard("{Escape}");

  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(updated).toHaveBeenCalled());
  expect(updated.mock.calls[0]?.[0].elevenLabsVoice).toEqual(elevenLabsVoice);
});

test("a member does not see how strict it is or how its cloud voice speaks", async () => {
  const assistantsApi = createFakeAssistantsApi("elevenlabs");
  const [assistant] = await assistantsApi.list();
  render(
    <ReducedMotionProvider reduced>
      <AssistantPage
        member
        assistantsApi={assistantsApi}
        aiProvidersApi={createFakeAiProvidersApi()}
        speechApi={createFakeSpeechApi()}
        assistant={assistant ?? null}
        onSaved={() => {}}
        onRemoved={() => {}}
      />
    </ReducedMotionProvider>,
  );
  await screen.findByRole("textbox", { name: /^Name/ });
  expect(screen.queryByRole("slider")).toBeNull();
});

test("leaving an assistant with unsaved changes asks first, and Stay keeps the page", async () => {
  const user = userEvent.setup();
  render(
    <ReducedMotionProvider reduced>
      <AssistantsSection
        assistantsApi={createFakeAssistantsApi()}
        aiProvidersApi={createFakeAiProvidersApi()}
        speechApi={createFakeSpeechApi()}
        initialChosenId="assistant-1"
      />
    </ReducedMotionProvider>,
  );
  await user.type(await screen.findByRole("textbox", { name: /^Name/ }), "x");
  await user.click(screen.getByRole("button", { name: "Add an assistant" }));
  expect(await screen.findByText("Save your changes?")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Stay" }));
  await waitFor(() =>
    expect(screen.queryByText("Save your changes?")).toBeNull(),
  );
  expect(
    (screen.getByRole("textbox", { name: /^Name/ }) as HTMLInputElement).value,
  ).toBe("Heemx");
});

test("the last assistant cannot be removed, and a blank name is a problem", async () => {
  const assistants = createFakeAssistantsApi();
  const [only] = await assistants.list();
  await expect(assistants.remove(only.assistantId)).rejects.toThrow(
    LAST_ASSISTANT,
  );
  const draft = newAssistantDraft([]);
  expect(draft.providerName).toBeNull();
  expect(draftProblem(draft)).toBe("Give the assistant a name.");
  expect(draftProblem({ ...draft, assistantName: "Juno" })).toBeUndefined();
});

test("a provider changed and changed back still waits for a model", () => {
  const saved = {
    ...newAssistantDraft([]),
    assistantName: "Juno",
    providerName: "ollama" as const,
    modelName: "m1",
  };
  // A to B to A: the model was cleared on the way and the provider is the saved one.
  const draft = { ...saved, modelName: "" };
  expect(draftProblem(draft, saved)).toBe(
    "Choose a model of the new provider.",
  );
  expect(draftProblem({ ...draft, modelName: "m2" }, saved)).toBeUndefined();
});
