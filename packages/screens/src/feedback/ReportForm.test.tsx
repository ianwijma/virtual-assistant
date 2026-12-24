// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { FeedbackRows } from "./FeedbackRows";
import { ReportForm } from "./ReportForm";

afterEach(cleanup);

// jsdom has no matchMedia; the components ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

const still = (element: ReactElement) => (
  <ReducedMotionProvider reduced>{element}</ReducedMotionProvider>
);

const form = (words: string, failure?: "refused") =>
  still(
    <ReportForm
      kind="bug_report"
      words={words}
      onWordsChange={() => {}}
      onSend={() => {}}
      failure={failure}
    />,
  );

const sendIsOff = () =>
  screen.getByRole<HTMLButtonElement>("button", { name: "Send" }).disabled;

test("Send is off without words or with only spaces", () => {
  const { rerender } = render(form(""));
  expect(sendIsOff()).toBe(true);
  rerender(form("  \n "));
  expect(sendIsOff()).toBe(true);
  rerender(form("It stops"));
  expect(sendIsOff()).toBe(false);
});

test("a refused report says so and keeps the words", () => {
  render(form("It stops", "refused"));
  expect(screen.getByRole("alert").textContent).toBe(
    "The report was not sent. Try again.",
  );
  expect(screen.getByRole<HTMLTextAreaElement>("textbox").value).toBe(
    "It stops",
  );
});

test("a waiting row says Waiting to send", () => {
  render(still(<FeedbackRows onOpen={() => {}} waiting={["bug_report"]} />));
  expect(screen.getByText("Waiting to send")).toBeTruthy();
  expect(screen.queryByText("Something does not work")).toBeNull();
});
