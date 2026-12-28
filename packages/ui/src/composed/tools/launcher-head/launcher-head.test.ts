import { describe, expect, it } from "vitest";
import { escapeStep, nextFocus } from "./launcher-head";

describe("launcher head keys", () => {
  it("Tab goes line, first chip, on, and from the last chip back to the line", () => {
    expect(nextFocus("line", "Tab", false, 5)).toBe(0);
    expect(nextFocus(0, "Tab", false, 5)).toBe(1);
    expect(nextFocus(4, "Tab", false, 5)).toBe("line");
    // Over an open area Tab goes on into it.
    expect(nextFocus(4, "Tab", false, 5, true)).toBeUndefined();
  });

  it("Shift Tab goes back, from the first chip to the line", () => {
    expect(nextFocus(2, "Tab", true, 5)).toBe(1);
    expect(nextFocus(0, "Tab", true, 5)).toBe("line");
  });

  it("with no chips (talking) no key is the head's, so Tab is left alone", () => {
    expect(nextFocus("line", "Tab", false, 0)).toBeUndefined();
    expect(nextFocus("line", "Tab", true, 0)).toBeUndefined();
  });

  it("Left and Right do not wrap", () => {
    expect(nextFocus(0, "ArrowLeft", false, 5)).toBe(0);
    expect(nextFocus(4, "ArrowRight", false, 5)).toBe(4);
    expect(nextFocus(1, "ArrowRight", false, 5)).toBe(2);
    expect(nextFocus("line", "ArrowRight", false, 5)).toBeUndefined();
  });

  it("Esc clears the words, then leaves the area, then closes", () => {
    expect(escapeStep("tim", true)).toBe("clear-words");
    expect(escapeStep("", true)).toBe("leave-area");
    expect(escapeStep("", false)).toBe("close");
  });
});
