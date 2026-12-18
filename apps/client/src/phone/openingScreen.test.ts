import { expect, it } from "vitest";
import { openingScreens, resolveOpeningScreen } from "./openingScreen";

it("keeps each of the four screens", () => {
  for (const screen of openingScreens) {
    expect(resolveOpeningScreen(screen)).toBe(screen);
  }
});

it("falls back to the overview", () => {
  for (const saved of ["lists", "settings", "", 3, null, undefined, {}]) {
    expect(resolveOpeningScreen(saved)).toBe("overview");
  }
});
