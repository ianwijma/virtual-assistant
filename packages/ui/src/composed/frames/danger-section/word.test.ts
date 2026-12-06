import { describe, expect, it } from "vitest";
import { checkDangerWord } from "./word";

describe("checkDangerWord", () => {
  it("is empty before anything is typed", () => {
    expect(checkDangerWord("", "Reset")).toBe("empty");
  });
  it("makes the word right only when typed exactly", () => {
    expect(checkDangerWord("Reset", "Reset")).toBe("right");
    expect(checkDangerWord("reset", "Reset")).toBe("wrong");
    expect(checkDangerWord("RESET", "Reset")).toBe("wrong");
    expect(checkDangerWord(" Reset ", "Reset")).toBe("wrong");
    expect(checkDangerWord("Reset ", "Reset")).toBe("wrong");
  });
  it("stays quiet while the word is still being typed", () => {
    expect(checkDangerWord("R", "Reset")).toBe("typing");
    expect(checkDangerWord("Rese", "Reset")).toBe("typing");
    expect(checkDangerWord("Rebo", "Reset")).toBe("typing");
  });
  it("is wrong only once a whole wrong word is typed", () => {
    expect(checkDangerWord("Reboot", "Reset")).toBe("wrong");
    expect(checkDangerWord("Resex", "Reset")).toBe("wrong");
    expect(checkDangerWord("Resets", "Reset")).toBe("wrong");
  });
});
