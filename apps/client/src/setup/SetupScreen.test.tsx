// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { deviceForm } from "./device-form";
import { SetupScreen } from "./SetupScreen";

vi.mock("./device-form", () => ({ deviceForm: vi.fn() }));
vi.mock("./serverSearch", () => ({
  canChoose: () => true,
  firstChoosable: () => undefined,
  // No search can run, so the address is typed.
  watchServers: (_walk: boolean, _found: unknown, failed: () => void) => {
    failed();
    return () => {};
  },
}));

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

/** Start the set-up on such a device and go on from the server pane. */
function pastServerPane(form: "desktop" | "tablet" | "phone") {
  vi.mocked(deviceForm).mockReturnValue(form);
  const bridge = { send: () => "m1", on: () => () => {} } as unknown as Bridge;
  render(<SetupScreen bridge={bridge} walk={false} onGranted={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Get started" }));
  fireEvent.change(screen.getByLabelText("Server address"), {
    target: { value: "heem.local" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
}

test("a desktop goes from the server to the sign-in, and back", () => {
  pastServerPane("desktop");
  expect(screen.queryByText("Whose device is this?")).toBeNull();
  expect(screen.getByLabelText("Email")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Back" }));
  expect(screen.getByLabelText("Server address")).toBeTruthy();
});

test.each(["tablet", "phone"] as const)("a %s is asked whose it is", (form) => {
  pastServerPane(form);
  expect(screen.getByRole("radio", { name: /Household/ })).toBeTruthy();
  expect(
    screen.getByRole("radio", { name: /Personal/, checked: true }),
  ).toBeTruthy();
  expect(screen.getByText(new RegExp(`My ${form}\\.`))).toBeTruthy();
});
