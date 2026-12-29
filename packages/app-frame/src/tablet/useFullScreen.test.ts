// @vitest-environment jsdom

import { cleanup, fireEvent, renderHook } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { onDevice } from "../platform/platform.fake";
import { useFullScreen } from "./useFullScreen";

afterEach(cleanup);

test("full screen on mount, Escape leaves it and F11 switches it", () => {
  const shown = { full: false };
  const wrapper = onDevice({
    fullScreen: {
      set: (on) => {
        shown.full = on;
      },
      toggle: () => {
        shown.full = !shown.full;
      },
    },
  });
  renderHook(() => useFullScreen(true), { wrapper });
  expect(shown.full).toBe(true);

  // A sheet that took the key prevented it.
  const taken = new KeyboardEvent("keydown", {
    key: "Escape",
    cancelable: true,
  });
  taken.preventDefault();
  window.dispatchEvent(taken);
  expect(shown.full).toBe(true);

  fireEvent.keyDown(window, { key: "Escape" });
  expect(shown.full).toBe(false);

  fireEvent.keyDown(window, { key: "F11" });
  expect(shown.full).toBe(true);
  fireEvent.keyDown(window, { key: "F11" });
  expect(shown.full).toBe(false);
});
