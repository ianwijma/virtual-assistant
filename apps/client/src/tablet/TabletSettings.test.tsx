// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { TabletSettings } from "./TabletSettings";

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  globalThis.ResizeObserver = class {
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

function setting(key: string, value: unknown) {
  return {
    setting_key: key,
    value,
    version: 1,
    owner: { type: "device", device: "d1" },
  };
}

/** A bridge whose settings read says the tablet goes dark by the hours. */
function fakeBridge() {
  const request = vi.fn(async (type: string, _body?: unknown) => {
    if (type === "device_copy.settings_read")
      return {
        body: {
          settings: [
            setting("light_and_dark", "time_of_day"),
            setting("night_screen", {
              night_screen: "figure_asleep",
              night_starts_at: "21:00",
              night_ends_at: "07:00",
            }),
          ],
          waiting_changes: [],
        },
      };
    return { body: { results: [] } };
  });
  const bridge = { request, on: () => () => {} } as unknown as Bridge;
  return { bridge, request };
}

test("picking the dark and light hours saves them with the night screen", async () => {
  const { bridge, request } = fakeBridge();
  render(<TabletSettings bridge={bridge} onClose={() => {}} />);

  const pick = async (field: string, option: string) => {
    fireEvent.click(await screen.findByRole("combobox", { name: field }));
    fireEvent.click(await screen.findByRole("option", { name: option }));
  };
  await pick("Dark from hour", "22");
  await pick("Dark from minute", ":30");
  await pick("Light from hour", "06");
  await pick("Light from minute", ":15");

  await vi.waitFor(() => {
    const saves = request.mock.calls.filter(
      ([type]) => type === "device_copy.settings_save",
    );
    expect(saves.length).toBe(4);
    const last = saves.at(-1)?.[1] as {
      changes: { setting_key: string; value: unknown }[];
    };
    expect(last.changes[0]?.setting_key).toBe("night_screen");
    expect(last.changes[0]?.value).toEqual({
      night_screen: "figure_asleep",
      night_starts_at: "22:30",
      night_ends_at: "06:15",
    });
  });
});
