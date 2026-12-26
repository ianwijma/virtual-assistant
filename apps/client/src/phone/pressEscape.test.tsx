// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { SettingsView } from "../settings/SettingsView";
import { pressEscape } from "./pressEscape";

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

test("Back closes the report page only, and the words stay", async () => {
  const onLeave = vi.fn();
  const bridge = {
    send: () => 0,
    on: () => () => {},
    request: async () => ({ type: "none", id: 1, body: {} }),
  } as unknown as Bridge;
  render(
    <ReducedMotionProvider reduced>
      <SettingsView
        store={{ load: async () => [], save: vi.fn() }}
        listeningApi={{
          read: vi.fn(),
          setMuted: vi.fn(),
          setAlways: vi.fn(),
          setKeys: vi.fn(),
          onStatus: () => () => {},
        }}
        hideListening
        initialGroupId="feedback"
        onLeave={onLeave}
        feedback={{ bridge, deviceForm: "phone" }}
      />
    </ReducedMotionProvider>,
  );
  fireEvent.click(await screen.findByText("Report a bug"));
  fireEvent.change(screen.getByRole("textbox", { name: "What went wrong?" }), {
    target: { value: "It stops" },
  });

  act(() => pressEscape());

  expect(onLeave).not.toHaveBeenCalled();
  expect(
    screen.queryByRole("textbox", { name: "What went wrong?" }),
  ).toBeNull();
  fireEvent.click(screen.getByText("Report a bug"));
  expect(
    screen.getByRole<HTMLTextAreaElement>("textbox", {
      name: "What went wrong?",
    }).value,
  ).toBe("It stops");
});

test("Back closes an open dangerous action only", () => {
  const onLeave = vi.fn();
  const state = {};
  render(
    <ReducedMotionProvider reduced>
      <SettingsView
        store={{ load: async () => [], save: vi.fn() }}
        listeningApi={{
          read: vi.fn(),
          setMuted: vi.fn(),
          setAlways: vi.fn(),
          setKeys: vi.fn(),
          onStatus: () => () => {},
        }}
        hideListening
        initialDraft={{}}
        initialGroupId="danger"
        onLeave={onLeave}
        dangerous={{
          runner: {
            subscribe: () => () => {},
            getSnapshot: () => state,
            run: vi.fn(),
            dismiss: () => {},
          },
          deviceId: "phone-1",
          signedIn: true,
        }}
      />
    </ReducedMotionProvider>,
  );
  return screen.findByText("Reset this app").then((row) => {
    fireEvent.click(row);
    expect(screen.getByRole("group", { name: "Reset this app" })).toBeTruthy();

    act(() => pressEscape());

    expect(onLeave).not.toHaveBeenCalled();
    expect(screen.queryByRole("group", { name: "Reset this app" })).toBeNull();
  });
});
