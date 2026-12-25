import { describe, expect, it } from "vitest";
import { darknessByHours, darknessFor, figureRestAt } from "./darkness";

const at = (hours: number, minutes = 0) =>
  new Date(2026, 0, 10, hours, minutes);

describe("darknessByHours", () => {
  it("is dark inside hours that stay in one day", () => {
    expect(darknessByHours(at(2), "01:00", "05:00", "clock")).toBe("dark");
  });

  it("is day outside them", () => {
    expect(darknessByHours(at(12), "01:00", "05:00", "clock")).toBe("day");
    expect(darknessByHours(at(5), "01:00", "05:00", "clock")).toBe("day");
  });

  it("runs past midnight when the end is not after the start", () => {
    expect(darknessByHours(at(23), "21:00", "07:00", "clock")).toBe("dark");
    expect(darknessByHours(at(3), "21:00", "07:00", "clock")).toBe("dark");
    expect(darknessByHours(at(7), "21:00", "07:00", "clock")).toBe("day");
    expect(darknessByHours(at(20, 59), "21:00", "07:00", "clock")).toBe("day");
  });

  it("uses 21:00 to 07:00 when none are stored", () => {
    expect(darknessByHours(at(22), undefined, undefined, "clock")).toBe("dark");
    expect(darknessByHours(at(12), undefined, undefined, "clock")).toBe("day");
  });

  it("never goes past night when the figure stays asleep", () => {
    expect(darknessByHours(at(23), "21:00", "07:00", "figure_asleep")).toBe(
      "night",
    );
  });
});

describe("figureRestAt", () => {
  it("lets the figure sleep at night only, and never in the dark", () => {
    expect(figureRestAt("day", false)).toBe("awake");
    expect(figureRestAt("dusk", false)).toBe("awake");
    expect(figureRestAt("night", false)).toBe("asleep");
    expect(figureRestAt("dark", false)).toBe("hidden");
  });

  it("wakes it while something rings", () => {
    expect(figureRestAt("night", true)).toBe("awake");
    expect(figureRestAt("dark", true)).toBe("hidden");
  });
});

describe("darknessFor", () => {
  it("follows the setting", () => {
    const noon = at(12);
    expect(darknessFor("light", noon, undefined, undefined, "clock")).toBe(
      "day",
    );
    expect(
      darknessFor("follow_device", at(23), undefined, undefined, "clock"),
    ).toBe("day");
    expect(darknessFor("dark", noon, undefined, undefined, "clock")).toBe(
      "dark",
    );
    expect(
      darknessFor("dark", noon, undefined, undefined, "figure_asleep"),
    ).toBe("night");
    expect(
      darknessFor("time_of_day", at(23), undefined, undefined, "clock"),
    ).toBe("dark");
    expect(
      darknessFor("room_light", at(23), undefined, undefined, "clock"),
    ).toBe("dark");
  });

  it("follows the room light when the setting is missing, else the hours", () => {
    const noon = at(12);
    expect(
      darknessFor(undefined, noon, undefined, undefined, "clock", "dark"),
    ).toBe("dark");
    expect(darknessFor(undefined, at(23), undefined, undefined, "clock")).toBe(
      "dark",
    );
    expect(darknessFor(undefined, noon, undefined, undefined, "clock")).toBe(
      "day",
    );
  });

  it("uses the room light step for room_light, never past night for figure_asleep", () => {
    const noon = at(12);
    expect(
      darknessFor("room_light", noon, undefined, undefined, "clock", "dusk"),
    ).toBe("dusk");
    expect(
      darknessFor("room_light", noon, undefined, undefined, "clock", "dark"),
    ).toBe("dark");
    expect(
      darknessFor(
        "room_light",
        noon,
        undefined,
        undefined,
        "figure_asleep",
        "dark",
      ),
    ).toBe("night");
  });
});
