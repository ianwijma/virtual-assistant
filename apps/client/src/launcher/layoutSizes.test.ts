import { expect, test } from "vitest";
import { layoutSizes } from "./layoutSizes";

const list = { width: 440, height: 500 };
const settings = { width: 930, height: 460 };
const fitted = { width: 800, height: 460 };

test("a size the app gave is no choice, also when it lands in another layout", () => {
  const sizes = layoutSizes();
  sizes.giving(settings, list);
  // The settings are left before the window got their size.
  sizes.giving(list, list);
  expect(sizes.resized("list", { width: 930, height: 461 })).toBe(false);
  expect(sizes.resized("list", list)).toBe(false);
  expect(sizes.of("list")).toEqual(list);
  // Fitted to a small screen: the size that was asked for stays.
  sizes.giving(fitted, list);
  expect(sizes.resized("settings", fitted)).toBe(false);
  expect(sizes.of("settings")).toEqual(settings);
});

test("a size a person gives is kept for that layout, also one the app gave before", () => {
  const sizes = layoutSizes();
  const chosen = { width: 600, height: 520 };
  expect(sizes.resized("list", chosen)).toBe(true);
  expect(sizes.of("list")).toEqual(chosen);
  expect(sizes.of("wide")).toEqual({ width: 540, height: 500 });
  sizes.giving(settings, chosen);
  sizes.resized("settings", settings);
  // Made smaller, and dragged back to exactly the size it had.
  expect(sizes.resized("settings", fitted)).toBe(true);
  expect(sizes.resized("settings", settings)).toBe(true);
  expect(sizes.of("settings")).toEqual(settings);
});
