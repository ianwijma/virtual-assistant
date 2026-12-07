import { describe, expect, it } from "vitest";
import { needYouLabel } from "./count";

describe("needYouLabel", () => {
  it("shows no chip when nothing needs the person", () => {
    expect(needYouLabel(0)).toBeNull();
  });

  it("counts what needs the person", () => {
    expect(needYouLabel(1)).toBe("1 needs you");
    expect(needYouLabel(3)).toBe("3 need you");
  });
});
