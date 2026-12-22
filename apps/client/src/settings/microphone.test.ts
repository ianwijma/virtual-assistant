import { expect, test } from "vitest";
import { microphoneOptions } from "./microphone";

test("the system default comes first, and a chosen input that is gone stays listed", () => {
  expect(microphoneOptions(["A", "B"], "")).toEqual([
    { value: "", label: "System default" },
    { value: "A", label: "A" },
    { value: "B", label: "B" },
  ]);
  expect(
    microphoneOptions(["A"], "Gone").map((option) => option.value),
  ).toEqual(["", "A", "Gone"]);
});
