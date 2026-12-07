import { describe, expect, it } from "vitest";
import { rowShortcut } from "./shortcut";

const press = (over: Partial<Parameters<typeof rowShortcut>[0]> = {}) => ({
  key: "d",
  ctrlKey: true,
  shiftKey: false,
  altKey: false,
  metaKey: false,
  target: { tagName: "BUTTON" },
  ...over,
});

describe("rowShortcut", () => {
  it("maps Ctrl D and Ctrl L", () => {
    expect(rowShortcut(press())).toBe("settle");
    expect(rowShortcut(press({ key: "L" }))).toBe("snooze");
  });

  it("needs Ctrl alone", () => {
    expect(rowShortcut(press({ key: "L", shiftKey: true }))).toBeNull();
    expect(rowShortcut(press({ altKey: true }))).toBeNull();
    expect(rowShortcut(press({ metaKey: true }))).toBeNull();
    expect(rowShortcut(press({ ctrlKey: false }))).toBeNull();
  });

  it("ignores controls the person types in", () => {
    expect(rowShortcut(press({ target: { tagName: "INPUT" } }))).toBeNull();
    expect(rowShortcut(press({ target: { tagName: "TEXTAREA" } }))).toBeNull();
    expect(rowShortcut(press({ target: { tagName: "SELECT" } }))).toBeNull();
    expect(
      rowShortcut(
        press({ target: { tagName: "DIV", isContentEditable: true } }),
      ),
    ).toBeNull();
  });
});
