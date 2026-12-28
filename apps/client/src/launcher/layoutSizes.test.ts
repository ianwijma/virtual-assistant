import { expect, test } from "vitest";
import { layoutSizes } from "./layoutSizes";

test("a size the app gave is no choice, also when it lands in another layout", () => {
  const sizes = layoutSizes();
  sizes.giving({ width: 930, height: 460 });
  // The settings were left before the window got their size.
  expect(sizes.resized("list", { width: 930, height: 461 })).toBe(false);
  expect(sizes.of("list")).toEqual({ width: 440, height: 500 });
  // Fitted to a small screen: the size that was asked for stays.
  sizes.giving({ width: 800, height: 460 });
  expect(sizes.resized("settings", { width: 800, height: 460 })).toBe(false);
  expect(sizes.of("settings")).toEqual({ width: 930, height: 460 });
});

test("a size a person gives is kept for that layout alone", () => {
  const sizes = layoutSizes();
  expect(sizes.resized("list", { width: 600, height: 520 })).toBe(true);
  expect(sizes.of("list")).toEqual({ width: 600, height: 520 });
  expect(sizes.of("wide")).toEqual({ width: 540, height: 500 });
});
