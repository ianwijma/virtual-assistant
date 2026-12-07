import { describe, expect, it } from "vitest";
import { atFoot } from "./follow";

describe("atFoot", () => {
  it("is true at the foot, also within a rounding pixel", () => {
    expect(
      atFoot({ scrollTop: 600, scrollHeight: 1000, clientHeight: 400 }),
    ).toBe(true);
    expect(
      atFoot({ scrollTop: 598.5, scrollHeight: 1000, clientHeight: 400 }),
    ).toBe(true);
  });

  it("is false when the reader scrolled up", () => {
    expect(
      atFoot({ scrollTop: 300, scrollHeight: 1000, clientHeight: 400 }),
    ).toBe(false);
  });

  it("is true when nothing scrolls", () => {
    expect(atFoot({ scrollTop: 0, scrollHeight: 300, clientHeight: 300 })).toBe(
      true,
    );
  });
});
