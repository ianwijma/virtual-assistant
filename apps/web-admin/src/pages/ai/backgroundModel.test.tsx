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
import { createFakeSpeechApi } from "../speech/api";
import { AiProvidersPage } from "./AiProvidersPage";
import { createServerAiProvidersApi } from "./api";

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

afterEach(cleanup);

/** A server with both providers ready. It refuses the model `refused`. */
function server() {
  const sent: [string, unknown][] = [];
  let model: unknown = null;
  const bridge = {
    async request(type: string, body: { model?: { model_name: string } }) {
      if (type === "ai_providers.list") {
        const providers = [
          { provider_name: "openrouter", needs_key: true, state: "ready" },
          { provider_name: "ollama", needs_key: false, state: "ready" },
        ];
        return { type: "ai_providers.listed", body: { providers } };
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
