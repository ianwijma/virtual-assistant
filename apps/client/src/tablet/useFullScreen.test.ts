// @vitest-environment jsdom

import { cleanup, fireEvent, renderHook } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { useFullScreen } from "./useFullScreen";

const shown = vi.hoisted(() => ({ full: false }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    setFullscreen: async (full: boolean) => {
      shown.full = full;
    },
    isFullscreen: async () => shown.full,
  }),
}));

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
});

test("full screen on mount, Escape leaves it and F11 switches it", async () => {
  Reflect.set(window, "__TAURI_INTERNALS__", {});
  renderHook(() => useFullScreen(true));
  await vi.waitFor(() => expect(shown.full).toBe(true));

  // A sheet that took the key prevented it.
  const taken = new KeyboardEvent("keydown", {
    key: "Escape",
    cancelable: true,
  });
  taken.preventDefault();
  window.dispatchEvent(taken);
  await new Promise((done) => setTimeout(done, 20));
  expect(shown.full).toBe(true);

  fireEvent.keyDown(window, { key: "Escape" });
  await vi.waitFor(() => expect(shown.full).toBe(false));

  fireEvent.keyDown(window, { key: "F11" });
  await vi.waitFor(() => expect(shown.full).toBe(true));
  fireEvent.keyDown(window, { key: "F11" });
  await vi.waitFor(() => expect(shown.full).toBe(false));
});
