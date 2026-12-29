import { expect, test } from "vitest";
import { layoutSizes } from "./layoutSizes";

const list = { width: 440, height: 500 };
const area = { width: 760, height: 560 };
const fitted = { width: 700, height: 560 };

test("a size the app gave is no choice, also when it lands in another layout", () => {
  const sizes = layoutSizes();
  sizes.giving(area, list);
  // The area is left before the window got its size.
  sizes.giving(list, list);
  expect(sizes.resized("list", { width: 760, height: 561 })).toBe(false);
  expect(sizes.resized("list", list)).toBe(false);
  expect(sizes.of("list")).toEqual(list);
  // Fitted to a small screen: the size that was asked for stays.
  sizes.giving(fitted, list);
  expect(sizes.resized("area", fitted)).toBe(false);
  expect(sizes.of("area")).toEqual(area);
});

test("a size a person gives is kept for that layout, also one the app gave before", () => {
  const sizes = layoutSizes();
  const chosen = { width: 600, height: 520 };
  expect(sizes.resized("list", chosen)).toBe(true);
  expect(sizes.of("list")).toEqual(chosen);
  expect(sizes.of("wide")).toEqual({ width: 540, height: 500 });
  sizes.giving(area, chosen);
  sizes.resized("area", area);
  // Made smaller, and dragged back to exactly the size it had.
  expect(sizes.resized("area", fitted)).toBe(true);
  expect(sizes.resized("area", area)).toBe(true);
  expect(sizes.of("area")).toEqual(area);
});
