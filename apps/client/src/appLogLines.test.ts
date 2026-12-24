// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { keepPageLogLines } from "./appLogLines";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const { error, warn } = console;
const originalWarn = vi.fn();
let answer: () => void = () => {};

/** Every line of every call so far. */
const sent = (): string[] =>
  invoke.mock.calls.flatMap(([, sent]) => sent.lines);

beforeEach(() => {
  // Each call waits until the test answers it.
  invoke.mockReset().mockImplementation(
    () =>
      new Promise<void>((resolve) => {
        answer = resolve;
      }),
  );
  originalWarn.mockReset();
  console.warn = originalWarn;
  Object.assign(window, { __TAURI_INTERNALS__: {} });
  keepPageLogLines();
});

afterEach(() => {
  Object.assign(console, { error, warn });
});

it("sends one call at a time and keeps the newest 200 waiting lines", async () => {
  for (let number = 0; number <= 201; number++) console.warn(number);
  expect(invoke).toHaveBeenCalledTimes(1);

  answer();
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledTimes(2));
  const lines: string[] = invoke.mock.calls[1]?.[1].lines;
  expect(lines).toHaveLength(200);
  expect(lines[0]).toBe("[page] 2");
  expect(lines.at(-1)).toBe("[page] 201");
});

it("replaces half an emoji and leaves a whole one", () => {
  console.warn("\uD83D 😀");
  expect(sent()).toEqual(["[page] \uFFFD 😀"]);
});

it("takes values that log again or cannot be printed", () => {
  const logsAgain = {
    toJSON: () => {
      console.warn("inside");
      return "outside";
    },
  };
  const bare = Object.create(null);
  bare.self = bare;
  console.warn(logsAgain, bare);
  expect(sent()).toEqual(['[page] "outside" [unprintable]']);
  expect(originalWarn).toHaveBeenCalledWith("inside");
  expect(originalWarn).toHaveBeenCalledWith(logsAgain, bare);
});
