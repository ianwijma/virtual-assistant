// @vitest-environment jsdom
import { expect, it, vi } from "vitest";
import { keepPageLogLines, pageLogLines } from "./pageLogLines";

it("keeps only the message of what the page logs", () => {
  const { error, warn } = console;
  console.error = vi.fn();
  console.warn = vi.fn();
  keepPageLogLines();
  console.error("Save failed", { words: "private" }, new Error("no answer"));
  Object.assign(console, { error, warn });
  expect(pageLogLines().at(-1)).toBe(
    "[page] Save failed [object] Error: no answer",
  );
});
