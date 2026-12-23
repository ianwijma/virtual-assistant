import { describe, expect, it } from "vitest";
import { atFoot, stillFollows } from "./follow";

describe("stillFollows", () => {
  const grown = { scrollTop: 600, scrollHeight: 1028, clientHeight: 400 };

  it("goes on when a card grew after the thread's own scroll", () => {
    expect(stillFollows(true, 600, grown)).toBe(true);
  });

  it("ends when the reader scrolls up, and stays so while a card grows", () => {
    expect(stillFollows(true, 640, grown)).toBe(false);
    expect(stillFollows(false, 600, grown)).toBe(false);
  });
});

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
