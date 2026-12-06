import { describe, expect, it } from "vitest";
import { confirmationKey, shownTyped } from "./typed-claim";

const backup = confirmationKey({ id: "backup", word: "Delete" });
const profile = confirmationKey({ id: "profile", word: "Delete" });

describe("shownTyped", () => {
  it("shows what was typed here for the open action", () => {
    expect(shownTyped({ key: backup, text: "Delete" }, backup, "Delete")).toBe(
      "Delete",
    );
  });

  it("hides words left over from another action", () => {
    // Switched to profile: the claim is fresh, the parent still says Delete.
    expect(shownTyped({ key: profile, text: "" }, profile, "Delete")).toBe("");
    // D typed for profile, the parent has not published it yet.
    expect(shownTyped({ key: profile, text: "D" }, profile, "Delete")).toBe("");
    // The parent caught up.
    expect(shownTyped({ key: profile, text: "D" }, profile, "D")).toBe("D");
  });

  it("needs fresh typing once the action has been done", () => {
    const idle = confirmationKey({ id: "backup", word: "Reset" });
    const done = confirmationKey({
      id: "backup",
      word: "Reset",
      status: "done",
    });
    expect(done).toBeNull();
    // idle -> working -> done -> idle: the claim restarts empty at done.
    const claim = { key: done, text: "" };
    expect(shownTyped(claim, idle, "Reset")).toBe("");
  });

  it("needs fresh typing when the word changes or nothing is open", () => {
    const reset = confirmationKey({ id: "backup", word: "Reset" });
    expect(shownTyped({ key: backup, text: "Delete" }, reset, "Delete")).toBe(
      "",
    );
    expect(shownTyped({ key: null, text: "Delete" }, null, "Delete")).toBe("");
  });
});
