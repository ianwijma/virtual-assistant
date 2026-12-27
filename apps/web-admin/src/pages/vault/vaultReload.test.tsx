// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createFakeVaultApi } from "./api";
import { VaultPage } from "./VaultPage";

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

const open = () =>
  render(
    <ReducedMotionProvider reduced>
      <VaultPage api={createFakeVaultApi([])} />
    </ReducedMotionProvider>,
  );

test("after a reload the name is back, and the value is asked for again", () => {
  open();
  fireEvent.click(screen.getByRole("button", { name: "Add a secret" }));
  fireEvent.change(screen.getByLabelText("Name"), {
    target: { value: "search_key" },
  });
  fireEvent.change(screen.getByLabelText("Value"), {
    target: { value: "hunter2" },
  });
  const stored = { ...sessionStorage };
  expect(JSON.stringify(stored)).not.toContain("hunter2");
  // A page that closes forgets; one the browser throws away does not.
  cleanup();
  expect(sessionStorage.length).toBe(0);
  for (const [key, value] of Object.entries(stored)) {
    sessionStorage.setItem(key, value);
  }
  open();
  expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe(
    "search_key",
  );
  expect(screen.getByText("Type the value again.")).toBeTruthy();
});
