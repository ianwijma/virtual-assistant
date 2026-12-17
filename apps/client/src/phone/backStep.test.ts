import { expect, it } from "vitest";
import { backStep } from "./backStep";

const base = {
  sheetOpen: false,
  cardListOpen: false,
  inSettings: false,
  openKey: "overview",
  openingScreen: "overview",
  inSetup: false,
} as const;

it("leaves the app on a set-up pane", () => {
  expect(backStep({ ...base, inSetup: true, openKey: "timers" })).toBe(
    "leave-app",
  );
});

it("leaves the app at the opening screen with nothing open", () => {
  expect(backStep(base)).toBe("leave-app");
});

it("goes to the opening screen from another area", () => {
  expect(backStep({ ...base, openKey: "timers" })).toBe("to-opening-screen");
});

it("leaves Settings before going to the opening screen", () => {
  expect(backStep({ ...base, inSettings: true, openKey: "timers" })).toBe(
    "leave-settings",
  );
});

it("closes the card list before leaving Settings or the screen", () => {
  expect(
    backStep({
      ...base,
      cardListOpen: true,
      inSettings: true,
      openKey: "timers",
    }),
  ).toBe("close-card-list");
});

it("closes the sheet before everything else", () => {
  expect(
    backStep({ ...base, sheetOpen: true, inSettings: true, openKey: "chat" }),
  ).toBe("close-sheet");
});
