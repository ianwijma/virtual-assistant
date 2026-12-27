// @vitest-environment jsdom

import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { bundledLayouts } from "../../layouts";
import { AppLayout } from "../layout/AppLayout";
import { screenAreas } from "../layout/areas";
import type { WidthClass } from "../layout/width";
import { ListsArea } from "../lists/ListsArea";
import { TimersArea } from "../timers/TimersArea";
import { fakeCore } from "./fakeCore";
import { QuietProvider } from "./QuietProvider";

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
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

const groceries = {
  list_id: "g",
  list_name: "Groceries",
  list_kind: "checklist",
  may_make_private: false,
  shared_by_owner: false,
  may_change: true,
  shared_with: [],
  lines: [{ item_id: "i1", item_text: "Milk", ticked: false, added_at: 0 }],
};

const pasta = {
  timer: {
    timer_id: "t1",
    kind: "timer",
    label: "Pasta",
    set_on: "d1",
    ring_on: "d1",
    duration_ms: 600_000,
    repeat_days: [],
    next_due_at: 600_000,
  },
  state: "running",
};

function coreWith(lists: unknown[], timers: unknown[]) {
  return fakeCore({
    "device_copy.layout_read": ((request: { screen: string }) =>
      bundledLayouts[request.screen]) as () => unknown,
    "device_copy.lists_read": () => ({ lists }),
    "device_copy.people_read": () => ({ people: [] }),
    "device_copy.timers_read": () => ({ timers }),
    "device_copy.identity_read": () => ({ device_id: "d1" }),
  });
}

function areas(
  core: ReturnType<typeof fakeCore>,
  widthClass: WidthClass,
  openListId?: string,
) {
  return (
    <ReducedMotionProvider reduced>
      <QuietProvider bridge={core.bridge}>
        <AppLayout
          areas={screenAreas}
          barKeys={[]}
          openKey="lists"
          onOpen={() => {}}
          onBarChange={() => {}}
          widthClass={widthClass}
        >
          <ListsArea
            bridge={core.bridge}
            now={0}
            widthClass={widthClass}
            openListId={openListId}
          />
          <TimersArea bridge={core.bridge} now={0} widthClass={widthClass} />
        </AppLayout>
      </QuietProvider>
    </ReducedMotionProvider>
  );
}

for (const widthClass of ["narrow", "wide"] as const) {
  test(`home lost and back, ${widthClass}: banner, marks, count, wait line`, async () => {
    const core = coreWith([groceries], [pasta]);
    render(areas(core, widthClass, "g"));
    await core.start();
    await screen.findByText("Pasta");
    await waitFor(() => expect(screen.getByLabelText("Milk")).toBeTruthy());
    await core.stop(new Date(2026, 0, 1, 14, 2).getTime());
    const item = await core.keep("list:g/item:i1");
    const timer = await core.keep("timer:t1");
    const banners = () =>
      screen.queryAllByText(
        "Home cannot be reached. Showing the copy from 14:02.",
      );
    expect(banners().length).toBeGreaterThan(0);
    // The item and the timer; the wide list column marks the list's row too.
    const marks = widthClass === "wide" ? 3 : 2;
    await waitFor(() =>
      expect(screen.getAllByText("Waiting to send")).toHaveLength(marks),
    );
    const counted = widthClass === "wide" ? "2 changes waiting" : "2 waiting";
    expect(screen.getAllByText(counted).length).toBeGreaterThan(0);

    await core.start();
    expect(banners()).toHaveLength(0);
    expect(screen.getAllByRole("progressbar").length).toBeGreaterThan(0);
    await core.push(item);
    await waitFor(() =>
      expect(screen.getAllByText("Waiting to send")).toHaveLength(1),
    );
    await core.push(timer);
    await waitFor(() =>
      expect(screen.queryAllByText("Waiting to send")).toHaveLength(0),
    );
    expect(screen.queryByText("waiting", { exact: false })).toBeNull();
    expect(screen.queryByRole("progressbar")).toBeNull();
  });
}

test("with no lists, the wide list column has the count", async () => {
  const core = coreWith([], []);
  render(
    <QuietProvider bridge={core.bridge}>
      <ListsArea bridge={core.bridge} now={0} widthClass="wide" />
    </QuietProvider>,
  );
  await core.stop();
  await core.keep("list:g");
  expect(screen.getAllByText("1 change waiting")).toHaveLength(1);
});

test("empty lists and timers say their sentence", async () => {
  const core = coreWith([], []);
  render(areas(core, "narrow"));
  await core.start();
  expect(await screen.findByText("No lists yet.")).toBeTruthy();
  expect(await screen.findByText("No timers yet.")).toBeTruthy();
});
