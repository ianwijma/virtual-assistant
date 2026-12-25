import { expect, it } from "vitest";
import {
  coveredParts,
  daysInWords,
  hoursInWords,
  whenInWords,
  windowsForServer,
  windowsFromServer,
} from "./weekSchedule";

const DAY = 1440;

it("says days and hours in words", () => {
  expect(daysInWords(["friday", "monday"])).toBe("Monday and Friday");
  expect(daysInWords(["monday", "tuesday", "wednesday"])).toBe(
    "Monday to Wednesday",
  );
  expect(hoursInWords({ startMinute: 1350, endMinute: 420 })).toBe(
    "22:30 to 07:00",
  );
  expect(hoursInWords({ startMinute: 0, endMinute: 0 })).toBe("All day");
  expect(hoursInWords({ startMinute: 480, endMinute: 480 })).toBe(
    "08:00 to 08:00 the next day",
  );
  expect(whenInWords([])).toBe("Always");
});

it("draws a window past midnight on two days, and joins what overlaps or touches", () => {
  const windows = windowsFromServer([
    { weekdays: ["sunday"], start_minute: 1320, end_minute: 420 },
    { weekdays: ["monday"], start_minute: 360, end_minute: 480 },
    { weekdays: ["monday"], start_minute: 480, end_minute: 600 },
    { weekdays: ["tuesday"], start_minute: 0, end_minute: 0 },
  ]);
  expect(coveredParts(windows, "sunday")).toEqual([{ from: 1320, to: DAY }]);
  expect(coveredParts(windows, "monday")).toEqual([{ from: 0, to: 600 }]);
  expect(coveredParts(windows, "tuesday")).toEqual([{ from: 0, to: DAY }]);
  expect(coveredParts(windows, "wednesday")).toEqual([]);
});

it("keeps the longest of two that start at the same minute of a day", () => {
  const windows = windowsFromServer([
    { weekdays: ["monday", "tuesday"], start_minute: 1320, end_minute: 1380 },
    { weekdays: ["monday"], start_minute: 1320, end_minute: 420 },
  ]);
  expect(windowsForServer(windows)).toEqual([
    { weekdays: ["tuesday"], start_minute: 1320, end_minute: 1380 },
    { weekdays: ["monday"], start_minute: 1320, end_minute: 420 },
  ]);
});
