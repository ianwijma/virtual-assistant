// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeAll, expect, it } from "vitest";
import { createServerHouseholdAccentApi } from "./api";
import { HouseholdAppearancePage } from "./HouseholdAppearancePage";

// jsdom has no matchMedia; the preview may ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

it("loads the household accent, saves a new one and keeps a denied change", async () => {
  const sent: { type: string; body: unknown }[] = [];
  const replies = [
    {
      type: "settings.values",
      body: {
        values: [{ setting_key: "accent", value: { accent_name: "moss" } }],
      },
    },
    { type: "settings.written", body: { denied: [] } },
    { type: "settings.written", body: { denied: ["accent"] } },
  ];
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      return replies.shift();
    },
  } as unknown as Bridge;
  render(
    <HouseholdAppearancePage api={createServerHouseholdAccentApi(bridge)} />,
  );
  const swatch = (name: string) => screen.getByRole("radio", { name });
  const save = () => screen.getByRole("button", { name: /^save/i });

  await screen.findByText("Household accent");
  expect(swatch("Moss").getAttribute("aria-checked")).toBe("true");

  fireEvent.click(swatch("Ember"));
  fireEvent.click(save());
  await expect
    .poll(() => screen.queryByRole("button", { name: /^save/i }))
    .toBeNull();
  expect(sent[1]).toEqual({
    type: "settings.write",
    body: {
      owner: { type: "household" },
      values: [{ setting_key: "accent", value: { accent_name: "ember" } }],
    },
  });

  fireEvent.click(swatch("Blossom"));
  fireEvent.click(save());
  await screen.findByText("The server did not save the accent.");
  expect(swatch("Blossom").getAttribute("aria-checked")).toBe("true");
  expect(save()).toBeTruthy();
});
