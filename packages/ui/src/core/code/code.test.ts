import { describe, expect, it } from "vitest";
import { digitsOnly, waitingBox } from "./code";

describe("digitsOnly", () => {
  it("drops everything but digits and cuts to the length", () => {
    expect(digitsOnly("48a1-9 2x6 7", 6)).toBe("481926");
    expect(digitsOnly("", 6)).toBe("");
  });

  it("strips before it cuts, so a pasted group of digits keeps all six", () => {
    expect(digitsOnly("123 456", 6)).toBe("123456");
    expect(digitsOnly("12 34 56 78", 6)).toBe("123456");
  });
});

describe("waitingBox", () => {
  it("is the first empty box, or -1 when complete", () => {
    expect(waitingBox("", 6)).toBe(0);
    expect(waitingBox("481", 6)).toBe(3);
    expect(waitingBox("481926", 6)).toBe(-1);
  });
});
