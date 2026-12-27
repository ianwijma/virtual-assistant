// @vitest-environment jsdom

import { expect, test } from "vitest";
import { afterClosing } from "./assistantWindow";

test("closing during a conversation does what the person chose", () => {
  const chosen = (closing: "bar" | "goes_on" | "ends") =>
    afterClosing("small", true, closing);
  expect(chosen("bar")).toEqual({ ends: false, shows: "bar" });
  expect(chosen("goes_on")).toEqual({ ends: false, shows: undefined });
  expect(chosen("ends")).toEqual({ ends: true, shows: undefined });
});

test("closing the bar ends the conversation, whatever was chosen", () => {
  for (const closing of ["bar", "goes_on", "ends"] as const)
    expect(afterClosing("bar", true, closing)).toEqual({
      ends: true,
      shows: undefined,
    });
});

test("without a conversation the window only closes", () => {
  expect(afterClosing("large", false, "bar")).toEqual({
    ends: false,
    shows: undefined,
  });
});
