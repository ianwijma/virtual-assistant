import type { DeviceSettingValue, SettingOwner } from "@heem/bridge";
import { expect, it } from "vitest";
import { shownAccentOf } from "./useShownAccent";

const household = { type: "household" } as const;
const thisDevice = { type: "device", device: "d1" } as const;
const otherDevice = { type: "device", device: "d2" } as const;
const person = { type: "person", person: "p1" } as const;

const accent = (owner: SettingOwner, name: string): DeviceSettingValue => ({
  owner,
  setting_key: "accent",
  value: { accent_name: name },
  version: 1,
});

it("shows the device's accent, then the person's, the household's, or tide", () => {
  const all = [
    accent(household, "moss"),
    accent(otherDevice, "cherry"),
    accent(person, "aurora"),
    accent(thisDevice, "ember"),
  ];
  const shown = (settings: DeviceSettingValue[], householdDevice = false) =>
    shownAccentOf(settings, [], "d1", householdDevice).className;

  expect(shown(all)).toBe("accent-ember");
  expect(shown(all.slice(0, 3))).toBe("accent-aurora");
  expect(shown(all.slice(0, 3), true)).toBe("accent-moss");
  expect(shown(all.slice(0, 2))).toBe("accent-moss");
  expect(shown([])).toBe("accent-tide");
});

const ownColours = (owner: SettingOwner): DeviceSettingValue => ({
  ...accent(owner, "own"),
  value: {
    accent_name: "own",
    accent_own_first_light_colour: "#112233",
    accent_own_first_dark_colour: "#223344",
    accent_own_second_light_colour: "#445566",
    accent_own_second_dark_colour: "#556677",
  },
});

it("shows a person's own colours only where the device has no accent", () => {
  const stored = [ownColours(person)];
  expect(shownAccentOf(stored, [], "d1", false).style).toBeDefined();
  expect(
    shownAccentOf([...stored, accent(thisDevice, "ember")], [], "d1", false),
  ).toEqual({ className: "accent-ember", householdAccent: { name: "tide" } });
});

it("shows the device's own colours over a person's built-in accent", () => {
  const shown = shownAccentOf(
    [accent(person, "aurora"), ownColours(thisDevice)],
    [],
    "d1",
    false,
  );
  expect(shown.style).toBeDefined();
  expect(shown.className).toBeUndefined();
});

it("shows the household's own colours when nothing else is set", () => {
  const shown = shownAccentOf([ownColours(household)], [], "d1", false);
  expect(shown.style).toBeDefined();
  expect(shown.householdAccent.colours?.first.light).toBe("#112233");
});

it("lets a waiting clear win over the stored accent", () => {
  const shown = shownAccentOf(
    [accent(household, "moss"), accent(thisDevice, "ember")],
    [{ owner: thisDevice, setting_key: "accent", value: null }],
    "d1",
    false,
  );
  expect(shown).toEqual({
    className: "accent-moss",
    householdAccent: { name: "moss" },
  });
});
