// @vitest-environment jsdom

import type { Bridge } from "@heem/bridge";
import { DangerSection, ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { createRoot } from "react-dom/client";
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

test("a dangerous action takes the focus also when it is opened at once", async () => {
  const scope = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
  const before = scope.IS_REACT_ACT_ENVIRONMENT;
  // React then runs its effects later, as in the app.
  scope.IS_REACT_ACT_ENVIRONMENT = false;
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  try {
    const drawn = new Promise((resolve) => {
      new MutationObserver(resolve).observe(page, { childList: true });
    });
    root.render(
      <DangerSection
        actions={[
          {
            id: "reset",
            icon: null,
            title: "Reset this app",
            summary: "Clears everything.",
            consequence: "It is gone.",
            word: "Reset",
          },
        ]}
      />,
    );
    await drawn;
    // Drawn, but the effects of this first drawing have not run yet.
    page.querySelector("button")?.click();
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(document.activeElement?.tagName).toBe("INPUT");
  } finally {
    root.unmount();
    page.remove();
    scope.IS_REACT_ACT_ENVIRONMENT = before;
  }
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
