import { describe, expect, it } from "vitest";
import { createFakeLogsApi } from "./index";
import {
  dayLabel,
  filterOf,
  groupByDay,
  positionOf,
  rangeLabel,
  scoreText,
  screenLabel,
  screensByStep,
  sinceOf,
  stepsOf,
  toolStepsOf,
  valueText,
  whoAsked,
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

  it("draws a tool as a step, and says what went wrong with it", () => {
    const call = (outcome: "done" | "timed_out" | "approval_needed") => ({
      tool_name: "web_search",
      started_at_ms: 200,
      ended_at_ms: 500,
      outcome,
    });
    const [done, late, asks] = toolStepsOf([
      call("done"),
      call("timed_out"),
      call("approval_needed"),
    ]);
    expect(done).toEqual({
      name: "Tool call",
      tool: "web_search",
      start: 200,
      duration: 300,
      failed: false,
      note: undefined,
    });
    expect([late?.failed, late?.note]).toEqual([true, "It took too long."]);
    expect([asks?.failed, asks?.note]).toEqual([
      false,
      "It needed an approval, and did not run in this request.",
    ]);
  });

  it("calls somebody without a person a guest, unless nothing says so", () => {
    const words = { asked_text: "Hi", answer_text: "" };
    const nameOf = (person: string) => `name of ${person}`;
    expect(whoAsked({ person: "p1", was_typed: false }, nameOf)).toBe(
      "name of p1",
    );
    expect(whoAsked({ words, was_typed: false }, nameOf)).toBe("Guest");
    expect(whoAsked({ was_typed: false }, nameOf)).toBe("Unknown");
  });

  it("puts each card with the step it was shown in", () => {
    const steps = stepsOf([
      { step_kind: "assistant_asked", at_ms: 0 },
      { step_kind: "voice_asked", at_ms: 400 },
      { step_kind: "finished", at_ms: 1300 },
    ]);
    const card = (screen_number: number, shown_at_ms: number) => ({
      screen_number,
      rounds_needed: screen_number,
      shown_at_ms,
    });
    // The third came after the request had ended: speech had failed.
    const cards = [card(1, 100), card(2, 400), card(3, 1500)];
    expect(
      screensByStep(steps, cards).map((step) => step.map(screenLabel)),
    ).toEqual([
      ["Composed a screen at 0.10 s"],
      ["Composed a screen at 0.40 s, written 2 times"],
      ["Composed a screen at 1.50 s, written 3 times"],
    ]);
  });

  it("says how close a wake word and a voice were", () => {
    const needed_percent = 80;
    expect(
      scoreText({
        score_percent: 68,
        needed_percent,
        heard_words: "Hey, chef",
      }),
    ).toBe("heard “Hey, chef”, 68% alike, 80% needed");
    expect(scoreText({ score_percent: 74, needed_percent })).toBe(
      "74% alike, 80% needed",
    );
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
      until: new Date(2026, 11, 11).getTime() - 1,
    });
    expect(
      filterOf(
        { range: "Custom range…", custom: { from: "", to: "2026-12-10" } },
        Date.now(),
      ),
    ).toEqual({ until: new Date(2026, 11, 11).getTime() - 1 });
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
      (await api.listTimelines({ person: "p2" })).rows.map(
        (one) => one.request_timeline_id,
      ),
    ).toEqual([1]);
    const before = (await api.listSettingChanges({})).rows;
    const target = before.find((one) => one.undoable);
    expect(target).toBeDefined();
    await api.undoSettingChange(target?.setting_change_id ?? 0);
    const after = (await api.listSettingChanges({})).rows;
    expect(
      after.find((one) => one.setting_change_id === target?.setting_change_id)
        ?.undone,
    ).toBe(true);
    expect(
      after.some((one) => one.undoes_setting_change_id !== undefined),
    ).toBe(true);
  });

  it("pages by 200, newest first, after the last row", async () => {
    const now = Date.now();
    const more = Array.from({ length: 210 }, (_, place) => ({
      decision_id: 100 + place,
      decided_at: now - 3 * 86_400_000 - place * 1000,
      device: "d1",
      from_state: "idle",
      to_state: "listening",
      reason_code: "wake_word",
      reason_text: `Older decision ${place}`,
    }));
    const api = createFakeLogsApi(now, more);
    const first = await api.listSummoning({});
    expect(first.rows).toHaveLength(200);
    expect(first.olderEntriesExist).toBe(true);
    const last = first.rows[first.rows.length - 1];
    if (!last) throw new Error("no rows");
    const second = await api.listSummoning({}, positionOf("summoning", last));
    expect(second.rows).toHaveLength(12);
    expect(second.olderEntriesExist).toBe(false);
    expect(second.rows[second.rows.length - 1]?.reason_text).toBe(
      "Older decision 209",
    );
  });
});
