// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { createFakeFeaturesInterface } from "./features";
import { LiveInformationPage } from "./LiveInformationPage";
import { createLiveInformation } from "./serverLiveInformation";

// jsdom has no matchMedia and no ResizeObserver; the rows and the menu ask.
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

it("chooses another town and tests only what is saved", async () => {
  const fake = createFakeFeaturesInterface();
  const user = userEvent.setup();
  render(
    <HeemIconProvider>
      <LiveInformationPage features={fake} />
    </HeemIconProvider>,
  );
  await user.type(await screen.findByLabelText("Choose another town"), "spr");
  await user.click(
    await screen.findByRole("button", { name: "Choose Springfield, MO, US" }),
  );
  const test = () => screen.getByRole("button", { name: "Test the weather" });
  expect(test()).toHaveProperty("disabled", true);

  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(() => expect(test()).toHaveProperty("disabled", false));
  expect((await fake.loadLiveInformation()).town?.townName).toBe("Springfield");
  await user.click(test());
  await screen.findByText(/It works/);
});

/** A bridge over one stored settings body. */
function bridgeOver(settings: Record<string, unknown>, refusal?: string) {
  const written: Record<string, unknown>[] = [];
  const bridge = {
    request: async (type: string, body: Record<string, unknown>) => {
      if (type === "live_information.settings_write") {
        written.push(body);
        if (refusal) {
          return {
            type: "admin.refused",
            body: { reason: "invalid_value", detail: refusal },
          };
        }
      }
      return { type: "live_information.settings", body: settings };
    },
  } as unknown as Bridge;
  return { bridge, written };
}

const SETTINGS = {
  searxng_base_url: "https://search.home.example",
  searches_per_day_limit: null,
  searches_today_count: 0,
  weather_service: null,
  has_openweather_key: false,
  met_norway_contact: null,
  household_town: null,
};

it("a save keeps what another admin changed, and sends a key only when typed", async () => {
  const { bridge, written } = bridgeOver(SETTINGS);
  const features = createLiveInformation(bridge);
  const saved = {
    ...(await features.loadLiveInformation()),
    searchAddress: "https://old.home.example",
  };
  await features.saveLiveInformation({ ...saved, searchesPerDay: "50" }, saved);
  expect(written[0]).toMatchObject({
    searxng_base_url: "https://search.home.example",
    searches_per_day_limit: 50,
  });
  expect(written[0]).not.toHaveProperty("openweather_key");

  await expect(
    features.saveLiveInformation({ ...saved, searchesPerDay: "-1" }, saved),
  ).rejects.toThrow("a number from 1");
  expect(written).toHaveLength(1);
});

it("a refusal says what is wrong", async () => {
  const { bridge } = bridgeOver(SETTINGS, "OpenWeather needs a key");
  const features = createLiveInformation(bridge);
  const saved = await features.loadLiveInformation();
  await expect(
    features.saveLiveInformation(
      { ...saved, weatherService: "openweather" },
      saved,
    ),
  ).rejects.toThrow("OpenWeather needs a key.");
});
