import { describe, expect, it } from "vitest";
import { chooseIn, questionOf } from "./person-picker";

describe("chooseIn", () => {
  it("keeps one chosen, and a touch on it changes nothing", () => {
    expect(chooseIn(["a"], "b", false)).toEqual(["b"]);
    expect(chooseIn(["a"], "a", false)).toEqual(["a"]);
  });

  it("turns one on and off among several", () => {
    expect(chooseIn(["a"], "b", true)).toEqual(["a", "b"]);
    expect(chooseIn(["a", "b"], "a", true)).toEqual(["b"]);
  });
});

describe("questionOf", () => {
  it("says one or more for several", () => {
    expect(questionOf("person", true)).toBe("Choose one or more.");
    expect(questionOf("device", true)).toBe("Choose one or more.");
  });

  it("names a person or a device for one", () => {
    expect(questionOf("person", false)).toBe("Choose one person.");
    expect(questionOf("device", false)).toBe("Choose one device.");
  });
});
