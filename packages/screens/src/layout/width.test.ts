import { expect, test } from "vitest";
import { widthClass } from "./width";

test("the width classes change at 600 and 900", () => {
  expect(widthClass(599)).toBe("narrow");
  expect(widthClass(600)).toBe("rail");
  expect(widthClass(899)).toBe("rail");
  expect(widthClass(900)).toBe("wide");
});
