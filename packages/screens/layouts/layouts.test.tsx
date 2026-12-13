// @vitest-environment jsdom

import { A2uiScreen, ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { bundledLayouts } from "./bundled";

afterEach(cleanup);

// jsdom has no matchMedia; the components ask for it.
beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

const dataModel = {
  timers: [
    {
      timer_id: "t1",
      label: "Pasta",
      time_text: "04:32",
      place: "Kitchen tablet",
      state: "ringing",
      enabled: true,
    },
  ],
  alarms: [],
};

test("the timers layout shows a timer, and a replacement layout changes the screen", async () => {
  const actions: [string, Record<string, unknown>][] = [];
  const view = render(
    <ReducedMotionProvider reduced>
      <A2uiScreen
        layout={bundledLayouts.timers?.a2ui_layout ?? []}
        dataModel={dataModel}
        onAction={(name, context) => actions.push([name, context])}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
  screen.getByText("Stop").click();
  await waitFor(() =>
    expect(actions).toEqual([["timer.stop", { timer_id: "t1" }]]),
  );

  // A newer layout from the server: only a title, no cards.
  const replacement = [
    {
      version: "1.0",
      createSurface: { surfaceId: "timers", catalogId: "heem.local:catalog/1" },
    },
    {
      version: "1.0",
      updateComponents: {
        surfaceId: "timers",
        components: [
          {
            id: "root",
            component: "Note",
            title: "A new layout",
            text: { "@path": "/timers/0/label" },
          },
        ],
      },
    },
  ];
  vi.spyOn(console, "warn").mockImplementation(() => {});
  view.rerender(
    <ReducedMotionProvider reduced>
      <A2uiScreen layout={replacement} dataModel={dataModel} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("A new layout")).toBeTruthy());
  expect(screen.queryByText("Stop")).toBeNull();
});
