// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it } from "vitest";
import { ConversationsPage } from "./ConversationsPage";
import { createServerFeaturesInterface } from "./serverFeatures";

// jsdom has no matchMedia and no ResizeObserver; the choice asks.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});
afterEach(cleanup);

/** A server that keeps the settings it is sent. */
function settingsServer() {
  const stored = new Map<string, unknown>();
  const bridge = {
    on: () => () => {},
    request: async (type: string, body: Record<string, unknown>) => {
      if (type === "settings.write") {
        for (const one of body.values as {
          setting_key: string;
          value: unknown;
        }[])
          stored.set(one.setting_key, one.value);
        return { type: "settings.written", body: { denied: [] } };
      }
      const values = [...stored].map(([setting_key, value]) => ({
        setting_key,
        value,
      }));
      return { type: "settings.values", body: { values } };
    },
  } as unknown as Bridge;
  return { features: createServerFeaturesInterface(bridge), stored };
}

it("shows the defaults, refuses a silence that is too short and saves both", async () => {
  const { features, stored } = settingsServer();
  const user = userEvent.setup();
  render(<ConversationsPage features={features} />);
  const silence = await screen.findByLabelText("Closes after a silence of");
  expect((silence as HTMLInputElement).value).toBe("30");

  await user.click(screen.getByText("Continuous"));
  await user.clear(silence);
  await user.type(silence, "2");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("The silence must be 5 to 300 whole seconds.");
  expect(stored.size).toBe(0);

  await user.type(silence, "0");
  const large = screen.getByLabelText("Asked-for cards stay large for");
  expect((large as HTMLInputElement).value).toBe("10");
  // Nothing typed counts as 0, which it cannot be.
  await user.clear(large);
  await user.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("A card stays large for 1 to 300 whole seconds.");
  await user.type(large, "15");
  await user.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(Object.fromEntries(stored)).toEqual({
      conversation_mode: "continuous",
      conversation_silence_seconds: 20,
      card_large_seconds: 15,
    }),
  );

  // Only what is edited is sent: another admin changed the silence meanwhile.
  stored.set("conversation_silence_seconds", 45);
  await user.clear(large);
  await user.type(large, "25");
  await user.click(await screen.findByRole("button", { name: "Save" }));
  await waitFor(() => expect(stored.get("card_large_seconds")).toBe(25));
  expect(stored.get("conversation_silence_seconds")).toBe(45);
});
