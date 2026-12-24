import { expect, it } from "vitest";
import { onAccentColour, onAccentCss } from "./on-accent";

it("puts near-black on a light colour and white on a deep one", () => {
  expect(onAccentColour("#c5d86d")).toBe("#0E1014");
  expect(onAccentColour("#0f5b66")).toBe("#FFFFFF");
});

it("chooses for light and for dark each", () => {
  expect(onAccentCss("light-dark(#0f5b66, #c5d86d)")).toBe(
    "light-dark(#FFFFFF, #0E1014)",
  );
  expect(onAccentCss("#0f5b66")).toBe("light-dark(#FFFFFF, #FFFFFF)");
  expect(onAccentCss("oklch(.58 .19 5)")).toBeUndefined();
});
