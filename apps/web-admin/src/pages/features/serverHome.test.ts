import type { Bridge } from "@heem/bridge";
import { expect, it } from "vitest";
import { TIME_ZONE_NOT_KNOWN } from "../../setup/firstRun";
import { timeIn } from "../../timeZones";
import { BUILT_IN_WAY_OF_TALKING } from "./features";
import { createHomeSettings } from "./serverHome";
import { createDraftController } from "./useDraft";

/** A server that keeps the settings it is sent, but refuses the keys in `denied`. */
function settingsServer(
  first: Record<string, unknown> = {},
  denied: string[] = [],
) {
  const stored = new Map<string, unknown>(Object.entries(first));
  const bridge = {
    on: () => () => {},
    request: async (type: string, body: Record<string, unknown>) => {
      if (type === "settings.write") {
        for (const one of body.values as {
          setting_key: string;
          value: unknown;
        }[])
          if (!denied.includes(one.setting_key))
            stored.set(one.setting_key, one.value);
        return { type: "settings.written", body: { denied } };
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
    digestNightStartsMinute: 1320,
    digestNightEndsMinute: 420,
  });

  const own = { ...first, wayOfTalking: "Rhyme.", digestNightEndsMinute: 0 };
  expect(await home.saveHome(own, first)).toEqual(own);
  await home.saveHome({ ...first, digestNightEndsMinute: 0 }, own);
  expect(Object.fromEntries(stored)).toEqual({
    assistant_way_of_talking: null,
    digest_night_ends_minute: 0,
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

it("keeps a refused zone in the field", async () => {
  const { home } = settingsServer({ household_time_zone: "Europe/Amsterdam" }, [
    "household_time_zone",
  ]);
  const controller = createDraftController(
    home.loadHome,
    home.saveHome,
    undefined,
    true,
  );
  await controller.load();
  const { draft } = controller.getSnapshot();
  if (draft === undefined) throw new Error("nothing was loaded");
  controller.setDraft({ ...draft, timeZone: "Mars/Olympus" });
  expect(await controller.save()).toBe(false);
  const after = controller.getSnapshot();
  expect(after.problem).toBe(TIME_ZONE_NOT_KNOWN);
  expect(after.draft?.timeZone).toBe("Mars/Olympus");
  expect(after.saved?.timeZone).toBe("Europe/Amsterdam");
});

it("says that a guessed zone is right without sending the zone", async () => {
  const { home, stored } = settingsServer({
    household_time_zone: "Europe/Amsterdam",
    household_time_zone_from_device: true,
  });
  const opened = await home.loadHome();
  expect(opened.zoneFromDevice).toBe(true);
  // Another tab corrects it meanwhile: that stays.
  stored.set("household_time_zone", "Europe/Lisbon");
  await home.saveHome({ ...opened, zoneFromDevice: false }, opened);
  expect(Object.fromEntries(stored)).toEqual({
    household_time_zone: "Europe/Lisbon",
    household_time_zone_from_device: false,
  });
});

it("does not break on a zone the browser does not know", () => {
  expect(timeIn("Mars/Olympus")).toBeUndefined();
  expect(timeIn("UTC", new Date("2026-12-27T14:05:00Z"))).toBe("14:05");
});
