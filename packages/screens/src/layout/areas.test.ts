import { expect, test } from "vitest";
import { defaultBarKeys, placeInSlot, screenAreas } from "./areas";

test("a new person's four are Overview, the assistant, Timeline and Chat", () => {
  expect(defaultBarKeys).toEqual(["overview", "assistant", "timeline", "chat"]);
  for (const key of defaultBarKeys) {
    expect(screenAreas.some((area) => area.key === key)).toBe(true);
  }
});

test("an area from outside the bar replaces the one in the slot", () => {
  expect(placeInSlot(defaultBarKeys, 2, "lists")).toEqual([
    "overview",
    "lists",
    "timeline",
    "chat",
  ]);
});

test("an area already on the bar swaps places with the one in the slot", () => {
  expect(placeInSlot(defaultBarKeys, 1, "chat")).toEqual([
    "chat",
    "assistant",
    "timeline",
    "overview",
  ]);
});
