// @vitest-environment jsdom

import { HeemIconProvider } from "@heem/assets/icons";
import { createBridge } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { App } from "./App";
import { createFakeServerTransport } from "./setup/fakeServer";

// The figure needs a canvas and its wasm.
vi.mock("./setup/WelcomeFigure", () => ({ WelcomeFigure: () => null }));

afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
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

test("a set-up offered before the first screen is drawn is not missed", async () => {
  const bridge = createBridge(createFakeServerTransport());
  // The welcome and `setup.needed` come before anything listens.
  await new Promise((resolve) => setTimeout(resolve));
  render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <App bridge={bridge} />
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
  expect(await screen.findByRole("heading", { name: "Hello" })).toBeTruthy();
  bridge.close();
});
