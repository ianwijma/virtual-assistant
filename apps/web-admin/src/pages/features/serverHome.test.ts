import type { Bridge } from "@heem/bridge";
import { expect, it } from "vitest";
import { timeIn } from "../../timeZones";
import { BUILT_IN_WAY_OF_TALKING } from "./features";
import { createHomeSettings } from "./serverHome";

/** A server that keeps the settings it is sent. */
function settingsServer(first: Record<string, unknown> = {}) {
  const stored = new Map<string, unknown>(Object.entries(first));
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
    zoneFromDevice: false,
    wayOfTalking: BUILT_IN_WAY_OF_TALKING,
  });

  const own = { ...first, wayOfTalking: "Rhyme." };
  expect(await home.saveHome(own, first)).toEqual(own);
  await home.saveHome(first, own);
  expect(Object.fromEntries(stored)).toEqual({
    assistant_way_of_talking: null,
  });
});

it("saves only what was edited, so another admin's change stays", async () => {
  const { home, stored } = settingsServer({
    household_time_zone: "Europe/Amsterdam",
  });
  const opened = await home.loadHome();
  // Another tab moves the household meanwhile.
  stored.set("household_time_zone", "Europe/Lisbon");
  const now = await home.saveHome(
    { ...opened, wayOfTalking: "Rhyme." },
    opened,
  );
  expect(now.timeZone).toBe("Europe/Lisbon");
});

it("saves a zone taken from a device once an admin says it is right", async () => {
  const { home, stored } = settingsServer({
    household_time_zone: "Europe/Amsterdam",
    household_time_zone_from_device: true,
  });
  const opened = await home.loadHome();
  expect(opened.zoneFromDevice).toBe(true);
  stored.delete("household_time_zone");
  await home.saveHome({ ...opened, zoneFromDevice: false }, opened);
  expect(stored.get("household_time_zone")).toBe("Europe/Amsterdam");
});

it("does not break on a zone the browser does not know", () => {
  expect(timeIn("Mars/Olympus")).toBeUndefined();
  expect(timeIn("UTC", new Date("2026-12-27T14:05:00Z"))).toBe("14:05");
});
