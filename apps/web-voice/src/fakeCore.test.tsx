// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { App } from "./App";
import { browserPlatform } from "./browserPlatform";
import { openFakeCore } from "./fakeCore";
import { createTabPlace } from "./tabPlace";

afterEach(() => {
  cleanup();
  history.replaceState(null, "", "/app/");
});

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

test.each(["personal", "personal_away"])(
  "the dev server shows the app with samples: %s",
  async (state) => {
    await act(async () => {
      render(
        <ReducedMotionProvider reduced>
          <App
            place={createTabPlace(undefined, "place")}
            core={{
              open: async (events) => openFakeCore(state, events),
              clearCopy: async () => {},
              prepareClearing: () => {},
            }}
            platform={{ ...browserPlatform, loadAnew: vi.fn() }}
          />
        </ReducedMotionProvider>,
      );
      // The stand-in's first messages, and the screen that the app opens on.
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    const open = (area: string) =>
      act(async () => {
        fireEvent.click(screen.getByRole("button", { name: area }));
      });
    expect(screen.getByText("Bins go out tonight")).toBeTruthy();
    await open("Lists");
    expect(screen.getAllByText("Shopping")).not.toEqual([]);
    await open("Timers");
    expect(screen.getAllByText("Pasta")).not.toEqual([]);
    await open("Chat");
    if (state === "personal") {
      expect(screen.getByText("Dinner ideas for Friday")).toBeTruthy();
    } else {
      expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
    }
  },
);
