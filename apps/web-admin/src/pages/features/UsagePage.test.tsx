// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, UsageLimitsState } from "@heem/bridge";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { createFakeFeaturesInterface } from "./features";
import { createUsage } from "./serverUsage";
import { UsagePage, whenWords } from "./UsagePage";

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

afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

it("shows what each service tells, and saves the warning", async () => {
  const fake = createFakeFeaturesInterface();
  const user = userEvent.setup();
  render(
    <HeemIconProvider>
      <UsagePage features={fake} />
    </HeemIconProvider>,
  );
  await screen.findByText("86% used");
  screen.getByText("62,300 of 100,000");
  screen.getByText("$41.20");
  screen.getByText("Cartesia tells what is left only with an admin key.");
  // Only what is told as a part of something has a bar.
  expect(screen.getAllByRole("progressbar")).toHaveLength(4);

  await user.clear(screen.getByLabelText("Warn at"));
  await user.click(screen.getByRole("button", { name: "Save" }));
  await vi.waitFor(async () =>
    expect((await fake.loadUsage()).settings.warnAtPercent).toBe(""),
  );
});

const STATE: UsageLimitsState = {
  // Not asked yet, as right after a restart.
  services: [],
  is_asking: true,
  warn_at_percent: 80,
  balance_warnings: [{ service_name: "deepgram", warn_below_amount: 10 }],
  has_cartesia_admin_key: false,
};

it("keeps the warnings of services that are not known yet", async () => {
  const written: unknown[] = [];
  const bridge = {
    request: async (type: string, body: unknown) => {
      if (type === "usage_limits.settings_write") written.push(body);
      return { type: "usage_limits.state", body: STATE };
    },
  } as unknown as Bridge;
  const usage = createUsage(bridge);
  const { settings } = await usage.loadUsage();
  await usage.saveUsage({ ...settings, warnAtPercent: "90%" }, settings);
  expect(written).toEqual([
    {
      warn_at_percent: 90,
      balance_warnings: [{ service_name: "deepgram", warn_below_amount: 10 }],
    },
  ]);
  await usage.saveUsage(
    { ...settings, warnBelowCartesia: "100,000", warnBelowDeepgram: "$2,50" },
    settings,
  );
  expect(written[1]).toMatchObject({
    balance_warnings: [
      { service_name: "cartesia", warn_below_amount: 100_000 },
      { service_name: "deepgram", warn_below_amount: 2.5 },
    ],
  });
  await expect(
    usage.saveUsage({ ...settings, warnAtPercent: "100" }, settings),
  ).rejects.toThrow("from 1 to 99");
});

it("names a day by how far it is", () => {
  const now = new Date(2026, 11, 28, 14, 0).getTime();
  const at = (day: number, hour: number) =>
    new Date(2026, 11, day, hour, 0).getTime();
  expect(whenWords(at(28, 16), now)).toBe("today at 16:00");
  expect(whenWords(at(31, 9), now)).toBe("on Thursday at 09:00");
  expect(whenWords(new Date(2027, 0, 14).getTime(), now)).toBe("on 14 January");
});
