import type { Bridge } from "@heem/bridge";
import { expect, it } from "vitest";
import { BUILT_IN_WAY_OF_TALKING } from "./features";
import { createHomeSettings } from "./serverHome";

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
      const values = [...stored]
        .filter(([, value]) => value !== null)
        .map(([setting_key, value]) => ({ setting_key, value }));
      return { type: "settings.values", body: { values } };
    },
  } as unknown as Bridge;
  return { home: createHomeSettings(bridge), stored };
}

it("shows the built-in words, and stores only words of the household's own", async () => {
  const { home, stored } = settingsServer();
  expect(BUILT_IN_WAY_OF_TALKING).toMatch(/^Talk like a person in the house\./);
  const first = await home.loadHome();
  expect(first).toEqual({
    timeZone: "",
    wayOfTalking: BUILT_IN_WAY_OF_TALKING,
  });

  await home.saveHome({ ...first, timeZone: "Europe/Amsterdam" });
  expect(Object.fromEntries(stored)).toEqual({
    household_time_zone: "Europe/Amsterdam",
    assistant_way_of_talking: null,
  });

  const own = { timeZone: "Europe/Amsterdam", wayOfTalking: "Rhyme." };
  expect(await home.saveHome(own)).toEqual(own);
});
