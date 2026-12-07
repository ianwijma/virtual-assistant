import { describe, expect, it } from "vitest";
import {
  emptyDayLine,
  nothingToday,
  nothingYet,
  type TimelineRow,
} from "./timeline";

const now: TimelineRow = { type: "now", id: "now" };
const coming: TimelineRow = {
  type: "item",
  id: "c",
  when: "coming",
  time: "19:30",
  card: null,
};
const happened: TimelineRow = {
  type: "item",
  id: "h",
  when: "happened",
  time: "18:12",
  card: null,
};
const day = (label: string): TimelineRow => ({
  type: "day",
  id: label,
  label,
});

describe("the sentence under Now", () => {
  it("says both are empty", () => {
    expect(emptyDayLine([now])).toBe(nothingToday);
  });

  it("says nothing has happened yet when only the past is empty", () => {
    expect(emptyDayLine([coming, now])).toBe(nothingYet);
  });

  it("says nothing when only what is coming is empty", () => {
    expect(emptyDayLine([now, happened])).toBeNull();
  });

  it("says nothing when both have items", () => {
    expect(emptyDayLine([coming, now, happened])).toBeNull();
  });

  it("counts only today, between the day labels", () => {
    const rows = [
      day("Tomorrow"),
      coming,
      day("Today"),
      now,
      day("Yesterday"),
      happened,
    ];
    expect(emptyDayLine(rows)).toBe(nothingToday);
  });
});
