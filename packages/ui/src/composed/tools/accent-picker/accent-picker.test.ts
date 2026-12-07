import { describe, expect, it } from "vitest";
import { accentName, isSamePair } from "./accent-picker";

describe("accent picker", () => {
  it("names an accent with a capital", () => {
    expect(accentName("ember")).toBe("Ember");
  });

  it("knows a pair by its two colours, whatever the case", () => {
    expect(isSamePair(["#0F7B8A", "#F2C14E"], ["#0f7b8a", "#f2c14e"])).toBe(
      true,
    );
    expect(isSamePair(["#0F7B8A", "#F2C14E"], ["#F2C14E", "#0F7B8A"])).toBe(
      false,
    );
    expect(isSamePair(undefined, ["#0F7B8A", "#F2C14E"])).toBe(false);
  });
});
