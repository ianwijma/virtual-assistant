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

it("shows the person's accent, then the device's, the household's, or tide", () => {
  const all = [
    accent(household, "moss"),
    accent(otherDevice, "cherry"),
    accent(thisDevice, "ember"),
    accent(person, "aurora"),
  ];
  const shown = (settings: DeviceSettingValue[], householdDevice = false) =>
    shownAccentOf(settings, [], "d1", householdDevice).className;

  expect(shown(all)).toBe("accent-aurora");
  expect(shown(all, true)).toBe("accent-ember");
  expect(shown(all.slice(0, 2))).toBe("accent-moss");
  expect(shown([])).toBe("accent-tide");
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
    householdAccentName: "moss",
  });
});
