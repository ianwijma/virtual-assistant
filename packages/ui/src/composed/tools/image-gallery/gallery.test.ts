import { describe, expect, it } from "vitest";
import { pictureCountText, stripParts } from "./gallery";

describe("image gallery", () => {
  it("shows five in the strip and counts the rest", () => {
    expect(stripParts(17)).toEqual({ shown: 5, more: 12 });
  });

  it("shows all of a gallery with five or fewer", () => {
    expect(stripParts(5)).toEqual({ shown: 5, more: 0 });
    expect(stripParts(3)).toEqual({ shown: 3, more: 0 });
  });

  it("counts pictures in words", () => {
    expect(pictureCountText(1)).toBe("1 picture");
    expect(pictureCountText(24)).toBe("24 pictures");
  });
});
