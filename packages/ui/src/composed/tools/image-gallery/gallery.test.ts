import { describe, expect, it } from "vitest";
import {
  arrowPlace,
  movedTo,
  nearestPlace,
  pictureCountText,
  stripParts,
} from "./gallery";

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

  it("moves one picture and keeps the order of the others", () => {
    const list = ["1", "2", "3", "4", "5"];
    expect(movedTo(list, 4, 1)).toEqual(["1", "5", "2", "3", "4"]);
    expect(movedTo(list, 0, 3)).toEqual(["2", "3", "4", "1", "5"]);
    expect(movedTo(list, 2, 2)).toEqual(list);
  });

  it("moves by the arrows and to the nearest place in a grid", () => {
    // Three columns: 0 1 2 / 3 4.
    const places = [0, 1, 2, 3, 4].map((at) => ({
      left: (at % 3) * 100,
      top: Math.floor(at / 3) * 80,
      width: 90,
      height: 70,
    }));
    const goes = (key: string, at: number) => arrowPlace(key, at, places);
    expect([goes("ArrowLeft", 0), goes("ArrowLeft", 3)]).toEqual([0, 2]);
    expect([goes("ArrowRight", 2), goes("ArrowRight", 4)]).toEqual([3, 4]);
    expect([goes("ArrowUp", 1), goes("ArrowUp", 4)]).toEqual([1, 1]);
    expect([goes("ArrowDown", 2), goes("ArrowDown", 3)]).toEqual([4, 3]);
    expect(nearestPlace(places, 130, 60)).toBe(1);
    // The empty end of the last row.
    expect(nearestPlace(places, 260, 120)).toBe(4);
  });
});
