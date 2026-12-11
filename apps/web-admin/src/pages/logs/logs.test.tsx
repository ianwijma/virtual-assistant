import { describe, expect, it } from "vitest";
import { createFakeLogsApi } from "./index";
import {
  dayLabel,
  filterOf,
  groupByDay,
  rangeLabel,
  sinceOf,
  stepsOf,
  valueText,
} from "./rows";

describe("log rows", () => {
  it("turns timeline points into steps with durations", () => {
    expect(
      stepsOf([
        { step_kind: "speech_ended", at_ms: 0 },
        { step_kind: "model_answered", at_ms: 400 },
        { step_kind: "reply_spoken", at_ms: 1300 },
      ]),
    ).toEqual([
      { name: "Speech ended", start: 0, duration: 400 },
      { name: "Model answered", start: 400, duration: 900 },
      { name: "Reply spoken", start: 1300, duration: 0 },
    ]);
  });

  it("groups by day label and formats values", () => {
    const now = new Date(2026, 10, 25, 12, 0).getTime();
    const yesterday = new Date(2026, 10, 24, 9, 0).getTime();
    const older = new Date(2026, 10, 23, 9, 0).getTime();
    expect(dayLabel(older, now)).toBe("Monday 23 November");
    expect(
      groupByDay([now, yesterday, older], (at) => at, now).map(
        (day) => day.label,
      ),
    ).toEqual(["Today", "Yesterday", "Monday 23 November"]);
    expect(valueText(true)).toBe("On");
    expect(valueText(undefined)).toBe("Not set");
    expect(valueText({ a: 1 })).toBe('{"a":1}');
  });

  it("builds the filter from the chips", () => {
    const now = Date.now();
    expect(filterOf({ person: "p2", range: "Any time" }, now)).toEqual({
      person: "p2",
    });
    expect(sinceOf("Last 7 days", now)).toBe(now - 7 * 86_400_000);
  });

  it("builds a custom range from local days", () => {
    const custom = { from: "2026-12-03", to: "2026-12-10" };
    expect(filterOf({ range: "Custom range…", custom }, Date.now())).toEqual({
      since: new Date(2026, 11, 3).getTime(),
      until: new Date(2026, 11, 10, 23, 59, 59, 999).getTime(),
    });
    expect(
      filterOf(
        { range: "Custom range…", custom: { from: "", to: "2026-12-10" } },
        Date.now(),
      ),
    ).toEqual({ until: new Date(2026, 11, 10, 23, 59, 59, 999).getTime() });
    expect(rangeLabel("Custom range…", custom)).toBe("3 Dec – 10 Dec");
    expect(rangeLabel("Custom range…", { from: "2026-12-03", to: "" })).toBe(
      "From 3 Dec",
    );
  });
});

describe("the fake logs api", () => {
  it("filters by person and undoes a change", async () => {
    const api = createFakeLogsApi();
    expect(
      (await api.listTimelines({ person: "p2" })).map(
        (one) => one.request_timeline_id,
      ),
    ).toEqual([1]);
    const before = await api.listSettingChanges({});
    const target = before.find((one) => one.undoable);
    expect(target).toBeDefined();
    await api.undoSettingChange(target?.setting_change_id ?? 0);
    const after = await api.listSettingChanges({});
    expect(
      after.find((one) => one.setting_change_id === target?.setting_change_id)
        ?.undone,
    ).toBe(true);
    expect(
      after.some((one) => one.undoes_setting_change_id !== undefined),
    ).toBe(true);
  });
});
