// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { keepTyped } from "../../typed/keptTyped";
import { createFakeSpeechApi } from "../speech/api";
import { AI_PROVIDERS_FORM, AiProvidersPage } from "./AiProvidersPage";
import { createFakeAiProvidersApi, createServerAiProvidersApi } from "./api";

// jsdom has no matchMedia and no ResizeObserver; the selector asks.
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

afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

/** A server with the `ready` providers. It refuses the model `refused`. */
function server({
  ready = ["openrouter", "ollama"],
  stored = null as unknown,
  refusesClear = (): boolean => false,
} = {}) {
  const sent: [string, unknown][] = [];
  let model = stored;
  const bridge = {
    async request(type: string, body: { model?: { model_name: string } }) {
      if (type === "ai_providers.list") {
        const providers = ready.map((name) => ({
          provider_name: name,
          needs_key: name === "openrouter",
          state: "ready",
        }));
        return { type: "ai_providers.listed", body: { providers } };
      }
      if (type === "background_model.clear" && refusesClear()) {
        return { type: "admin.refused", body: { reason: "invalid_value" } };
      }
      if (type === "vault.set") {
        sent.push([type, body]);
        return { type: "vault.saved", body: {} };
      }
      if (type === "background_model.set") {
        sent.push([type, body]);
        if (body.model?.model_name === "refused") {
          return { type: "admin.refused", body: { reason: "invalid_value" } };
        }
        model = body.model;
      }
      if (type === "background_model.clear") {
        sent.push([type, body]);
        model = null;
      }
      return { type: "background_model", body: { model } };
    },
  } as unknown as Bridge;
  return { api: createServerAiProvidersApi(bridge), sent };
}

function show(api: ReturnType<typeof server>["api"]) {
  render(
    <HeemIconProvider>
      <AiProvidersPage aiProvidersApi={api} speechApi={createFakeSpeechApi()} />
    </HeemIconProvider>,
  );
  return userEvent.setup();
}

it("does not keep an Ollama address that was not edited", async () => {
  const model = { providerName: "ollama", modelName: "qwen3:8b" };
  const fake = createFakeAiProvidersApi();
  await fake.saveAddress("ollama", "http://old:11434");
  const user = show(fake);
  await user.click(await screen.findByRole("button", { name: /^Ollama/ }));
  await user.type(screen.getByLabelText("Address"), "x");
  const kept = () => sessionStorage.getItem("heem.typed");
  expect(kept()).toContain("http://old:11434x");
  await user.type(screen.getByLabelText("Address"), "{Backspace}");
  expect(kept()).toBeNull();
  cleanup();

  // Only the model was changed when the browser threw the page away. Another
  // admin sets a new address before it is loaded again.
  keepTyped(AI_PROVIDERS_FORM, {
    openedName: "ollama",
    keyTyped: false,
    modelEdit: model,
  });
  await fake.saveAddress("ollama", "http://new:11434");
  show(fake);
  await waitFor(() =>
    expect((screen.getByLabelText("Address") as HTMLInputElement).value).toBe(
      "http://new:11434",
    ),
  );
  expect(kept()).not.toContain("http");
  await screen.findByText("1 change");
});

it("offers only the providers the server can use for background work", async () => {
  const user = show(
    server({ ready: ["claude_code", "codex", "openrouter"] }).api,
  );
  await user.click(await screen.findByRole("button", { name: /^Model/ }));
  const popup = within(
    await screen.findByRole("dialog", { name: "Choose a model" }),
  );
  popup.getByRole("button", { name: /OpenRouter/ });
  expect(popup.queryByText("Claude")).toBeNull();
  expect(popup.queryByText("Codex")).toBeNull();
  cleanup();

  show(server({ ready: ["claude_code", "codex"] }).api);
  await screen.findByText(
    "No AI provider for background work is set up. Set up OpenRouter or Ollama first.",
  );
  expect(screen.getByRole("button", { name: /^Model/ })).toHaveProperty(
    "disabled",
    true,
  );
});

it("Use no model is stored first, and a failed one never says no text goes out", async () => {
  let refuses = true;
  const { api, sent } = server({
    stored: { provider_name: "openrouter", model_name: "some/model" },
    refusesClear: () => refuses,
  });
  const user = show(api);
  const notSet = "Not set. No email text goes to an AI.";
  const sentTo = "The text of new emails is sent to OpenRouter.";
  await screen.findByText(sentTo);
  // The server has no message for an address yet, so saving one fails.
  await user.click(screen.getByRole("button", { name: /^Ollama/ }));
  await user.type(screen.getByLabelText("Address"), "0");
  await user.click(screen.getByRole("button", { name: "Use no model" }));
  screen.getByText(notSet);
  screen.getByText("2 changes");

  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("The server did not accept that value.");
  screen.getByText(sentTo);
  expect(screen.queryByText(notSet)).toBeNull();
  screen.getByText("2 changes");

  refuses = false;
  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("Not on the server yet.");
  expect(sent).toEqual([["background_model.clear", {}]]);
  screen.getByText(notSet);
  screen.getByText("1 change");
});

it("the model counts with the page, saves with it, and can be cleared", async () => {
  const { api, sent } = server();
  const changed = vi.fn();
  const speechApi = createFakeSpeechApi();
  const page = (saveRequest: number) => (
    <HeemIconProvider>
      <AiProvidersPage
        aiProvidersApi={api}
        speechApi={speechApi}
        onChangedChange={changed}
        saveRequest={saveRequest}
      />
    </HeemIconProvider>
  );
  const view = render(page(0));
  const user = userEvent.setup();
  const byName = async (name: string) => {
    await user.click(screen.getByRole("button", { name: /^Model/ }));
    const popup = within(
      await screen.findByRole("dialog", { name: "Choose a model" }),
    );
    await user.click(popup.getByRole("button", { name: /OpenRouter/ }));
    await user.click(
      popup.getByRole("button", { name: /^Use a model by name/ }),
    );
    await user.type(
      screen.getByRole("textbox", { name: "Use a model by name" }),
      name,
    );
    await user.click(screen.getByRole("button", { name: "Use" }));
  };

  await screen.findByText("Not set. No email text goes to an AI.");
  await byName("refused");
  screen.getByText("The text of new emails is sent to OpenRouter.");
  screen.getByText("1 change");
  expect(changed).toHaveBeenLastCalledWith(true);
  // A refusal shows as one line and keeps the change.
  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("The server did not accept that value.");
  screen.getByText("1 change");
  // The line now says what holds on the server, not what was chosen.
  screen.getByText("Not set. No email text goes to an AI.");
  expect(screen.queryByText(/is sent to OpenRouter/)).toBeNull();

  await user.click(screen.getByRole("button", { name: "Discard" }));
  screen.getByText("Not set. No email text goes to an AI.");
  expect(changed).toHaveBeenLastCalledWith(false);

  // With a key typed too, the host's save sends both.
  await user.click(
    screen.getByRole("button", { name: /^OpenRouter.*Many models/ }),
  );
  await user.type(screen.getByLabelText("Key"), "sk-new");
  await byName("google/gemini-2.5-flash");
  screen.getByText("2 changes");
  view.rerender(page(1));
  await waitFor(() => expect(screen.queryByText(/change/)).toBeNull());
  expect(sent.slice(-2)).toEqual([
    [
      "vault.set",
      { secret_name: "openrouter_api_key", secret_value: "sk-new" },
    ],
    [
      "background_model.set",
      {
        model: {
          provider_name: "openrouter",
          model_name: "google/gemini-2.5-flash",
        },
      },
    ],
  ]);

  await user.click(screen.getByRole("button", { name: "Use no model" }));
  screen.getByText("1 change");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByText("1 change")).toBeNull());
  expect(sent.at(-1)).toEqual(["background_model.clear", {}]);
});
