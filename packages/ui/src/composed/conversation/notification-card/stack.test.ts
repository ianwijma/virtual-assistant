import { describe, expect, it } from "vitest";
import { opensTheList, stackExtent, stackPlace } from "./stack";

describe("stackPlace", () => {
  it("shows the first three as cards", () => {
    expect(stackPlace(0, false).kind).toBe("card");
    expect(stackPlace(2, false)).toMatchObject({ kind: "card", steps: 2 });
  });

  it("shows two edges behind the third, then nothing", () => {
    expect(stackPlace(3, false)).toMatchObject({ kind: "edge", peeks: 1 });
    expect(stackPlace(4, false)).toMatchObject({ kind: "edge", peeks: 2 });
    expect(stackPlace(5, false).kind).toBe("hidden");
    expect(stackPlace(9, false).opacity).toBe(0);
  });

  it("opens every card into one list", () => {
    expect(stackPlace(6, true)).toMatchObject({ kind: "card", steps: 6 });
  });
});

describe("stackExtent", () => {
  it("counts the edges that show", () => {
    expect(stackExtent(2, false)).toEqual({ steps: 1, peeks: 0 });
    expect(stackExtent(4, false)).toEqual({ steps: 2, peeks: 1 });
    expect(stackExtent(7, false)).toEqual({ steps: 2, peeks: 2 });
  });

  it("is one step per card when open", () => {
    expect(stackExtent(8, true)).toEqual({ steps: 8, peeks: 0 });
  });
});

describe("opensTheList", () => {
  it("is the third card, only when more wait behind it", () => {
    expect(opensTheList(4, 2, false)).toBe(true);
    expect(opensTheList(3, 2, false)).toBe(false);
    expect(opensTheList(4, 1, false)).toBe(false);
    expect(opensTheList(4, 2, true)).toBe(false);
  });
});
