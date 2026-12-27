// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createFakeFeaturesInterface } from "./features";
import { RoutingView } from "./RoutingPage";

beforeAll(() => {
  // jsdom has neither; the components ask for them.
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});
afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

test("new hours and a new rule nobody changed close without a question", async () => {
  const features = createFakeFeaturesInterface();
  const [person] = await features.listRoutingPeople();
  const routing = await features.loadRouting(person?.personEmail ?? "");
  render(
    <ReducedMotionProvider reduced>
      <RoutingView draft={routing} onChange={() => {}} />
    </ReducedMotionProvider>,
  );
  const pressEscape = () => fireEvent.keyDown(document, { key: "Escape" });
  for (const name of ["Add quiet hours", "Add a rule"]) {
    fireEvent.click(screen.getByRole("button", { name }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    pressEscape();
    expect(screen.queryByRole("dialog")).toBeNull();
  }
  fireEvent.click(screen.getByRole("button", { name: "Add quiet hours" }));
  fireEvent.click(screen.getByRole("button", { name: "Monday" }));
  pressEscape();
  expect(screen.getByText("Save your changes?")).toBeTruthy();
});
