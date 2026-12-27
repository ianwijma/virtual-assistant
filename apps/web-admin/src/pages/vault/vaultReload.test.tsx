// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createFakeVaultApi, type VaultApi } from "./api";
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

test("a value the server refuses, saved from the question, leaves the sheet with the reason", async () => {
  let refuse = (_: Error) => {};
  const api: VaultApi = {
    ...createFakeVaultApi([]),
    setSecret: () =>
      new Promise((_, reject) => {
        refuse = reject;
      }),
  };
  render(
    <ReducedMotionProvider reduced>
      <VaultPage api={api} />
    </ReducedMotionProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Add a secret" }));
  fireEvent.change(screen.getByLabelText("Name"), {
    target: { value: "search_key" },
  });
  fireEvent.change(screen.getByLabelText("Value"), {
    target: { value: "hunter2" },
  });
  fireEvent.keyDown(document, { key: "Escape" });
  fireEvent.click(
    screen.getAllByRole("button", { name: "Save" }).at(-1) as Element,
  );
  expect(screen.getByLabelText("Value")).toBeTruthy();
  await act(async () => refuse(new Error("The vault is locked.")));
  expect(screen.getByText("The vault is locked.")).toBeTruthy();
  expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe(
    "search_key",
  );
});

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
