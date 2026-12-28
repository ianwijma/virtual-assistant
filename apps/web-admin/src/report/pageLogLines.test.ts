// @vitest-environment jsdom
import { expect, it, vi } from "vitest";
import { keepPageLogLines, pageLogLines, withoutSecrets } from "./pageLogLines";

it("takes out what looks like a secret, and keeps the rest", () => {
  const hex = "0123456789abcdef".repeat(4);
  for (const [line, kept] of [
    [
      "GET https://heem.local/people?code=123#top failed",
      "GET https://heem.local/people failed",
    ],
    ["at http://a.b/x.js?v=1:20", "at http://a.b/x.js"],
    ["ws://sam:pw@heem.local/connection", "ws://heem.local/connection"],
    ["Authorization: Bearer abc.def", "Authorization: Bearer [removed]"],
    ['{"token":"short"}', '{"token":"[removed]"}'],
    ["key ghp_abc123 refused", "key [removed] refused"],
    [`credential ${hex} is unknown`, "credential [removed] is unknown"],
    [
      "TypeError: cannot read reportKey of undefined",
      "TypeError: cannot read reportKey of undefined",
    ],
  ] as const) {
    expect(withoutSecrets(line)).toBe(kept);
  }
});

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
