import { describe, expect, it } from "vitest";
import { formatCount } from "./count";

describe("formatCount", () => {
  it("shows small numbers as they are", () => {
    expect(formatCount(0)).toBe("0");
    expect(formatCount(12)).toBe("12");
    expect(formatCount(99)).toBe("99");
  });
  it("shows 100 and more as 99+", () => {
    expect(formatCount(100)).toBe("99+");
    expect(formatCount(4000)).toBe("99+");
  });
});
