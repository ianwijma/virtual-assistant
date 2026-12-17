import type { Weekday } from "@heem/bridge";

/** The seven days in the order of the chips: Monday first. */
export const weekdays: { day: Weekday; letter: string; name: string }[] = [
  { day: "monday", letter: "M", name: "Monday" },
  { day: "tuesday", letter: "T", name: "Tuesday" },
  { day: "wednesday", letter: "W", name: "Wednesday" },
  { day: "thursday", letter: "T", name: "Thursday" },
  { day: "friday", letter: "F", name: "Friday" },
  { day: "saturday", letter: "S", name: "Saturday" },
  { day: "sunday", letter: "S", name: "Sunday" },
];

/** "07:00" or "9:00" as minutes since midnight; nothing for words that are not a time. */
export function parseClock(text: string): number | undefined {
  const match = /^(\d{1,2})[:.](\d{2})$/.exec(text.trim());
  if (!match) return undefined;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (hours > 23 || minutes > 59) return undefined;
  return hours * 60 + minutes;
}

/** Minutes since midnight as "07:00". */
export function clockWords(minuteOfDay: number): string {
  const hours = String(Math.floor(minuteOfDay / 60)).padStart(2, "0");
  const minutes = String(minuteOfDay % 60).padStart(2, "0");
  return `${hours}:${minutes}`;
}
