// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { A2uiScreen, ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { BundledLayoutScreen } from "./BundledLayoutScreen";
import { bundledLayouts } from "./bundled";
import timersV3 from "./fixtures/timers-v3.json";
import { listDataModel } from "./listData";
import { listsDataModel } from "./listsData";
import { timersDataModel } from "./timersData";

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

/** A bridge that answers reads, records sends and lets a test emit events. */
function fakeBridge(answers: Record<string, unknown>) {
  const sent: [string, unknown][] = [];
  const listeners = new Map<string, ((body: unknown) => void)[]>();
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return 0;
    },
    request: async (type: string, body: unknown) => {
      if (type === "device_copy.layout_read") {
        const name = (body as { screen: string }).screen;
        return {
          type: "device_copy.layout",
          id: 1,
          body: answers["device_copy.layout_read"] ?? bundledLayouts[name],
        };
      }
      const replyType = type.replace("_read", "");
      return { type: replyType, id: 1, body: answers[type] } as Envelope;
    },
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, [...(listeners.get(type) ?? []), listener]);
      return () => {};
    },
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;
  const emit = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  return { bridge, sent, emit };
}

test("a broken kept layout draws the bundled one", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: [null],
    },
    "device_copy.timers_read": {
      timers: [
        {
          timer: {
            timer_id: "t1",
            kind: "timer",
            label: "Pasta",
            set_on: "d1",
            repeat_days: [],
          },
          state: "running",
        },
      ],
    },
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
});

const pastaTimers = {
  timers: [
    {
      timer: {
        timer_id: "t1",
        kind: "timer",
        label: "Pasta",
        set_on: "d1",
        repeat_days: [],
      },
      state: "running",
    },
  ],
};

test("a kept layout with no root draws the bundled one", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: [
        {
          version: "1.0",
          createSurface: {
            surfaceId: "timers",
            catalogId: "heem.local:catalog/1",
          },
        },
      ],
    },
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
});

test("a kept layout with an unknown root component draws the bundled one", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: [
        {
          version: "1.0",
          createSurface: {
            surfaceId: "timers",
            catalogId: "heem.local:catalog/1",
          },
        },
        {
          version: "1.0",
          updateComponents: {
            surfaceId: "timers",
            components: [{ id: "root", component: "NoSuchThing" }],
          },
        },
      ],
    },
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
});

test("a Heem surface with an unqualified Column root, then a Basic surface, draws the bundled one", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: [
        {
          version: "1.0",
          createSurface: {
            surfaceId: "timers",
            catalogId: "heem.local:catalog/1",
          },
        },
        {
          version: "1.0",
          createSurface: {
            surfaceId: "other",
            catalogId:
              "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
          },
        },
        {
          version: "1.0",
          updateComponents: {
            surfaceId: "timers",
            components: [{ id: "root", component: "Column", children: [] }],
          },
        },
      ],
    },
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
});

const basicCatalogId =
  "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
const danglingChildLayout = [
  {
    version: "1.0",
    createSurface: { surfaceId: "timers", catalogId: basicCatalogId },
  },
  {
    version: "1.0",
    updateComponents: {
      surfaceId: "timers",
      components: [
        { id: "root", component: "Column", children: ["timerCard"] },
      ],
    },
  },
];

test("a kept layout whose child is never defined draws the bundled one", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: danglingChildLayout,
    },
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
});

test("an empty container that passes the static check raises a layout error", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const onLayoutError = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <A2uiScreen
        skipStaticCheck
        onLayoutError={onLayoutError}
        dataModel={{}}
        layout={danglingChildLayout}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(onLayoutError).toHaveBeenCalled());
});

test("a child defined inline in createSurface counts for a later updateComponents", async () => {
  const onLayoutError = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <A2uiScreen
        onLayoutError={onLayoutError}
        dataModel={{}}
        layout={[
          {
            version: "1.0",
            createSurface: {
              surfaceId: "inline",
              catalogId: basicCatalogId,
              components: [
                { id: "root", component: "Column", children: ["words"] },
                { id: "words", component: "Text", text: "Inline words" },
              ],
            },
          },
          {
            version: "1.0",
            updateComponents: {
              surfaceId: "inline",
              components: [
                { id: "root", component: "Column", children: ["words"] },
              ],
            },
          },
        ]}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Inline words")).toBeTruthy());
  expect(onLayoutError).not.toHaveBeenCalled();
});

test("a layout whole inline in createSurface, with no updateComponents, is drawn", async () => {
  const onLayoutError = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <A2uiScreen
        onLayoutError={onLayoutError}
        dataModel={{}}
        layout={[
          {
            version: "1.0",
            createSurface: {
              surfaceId: "inline",
              catalogId: basicCatalogId,
              components: [
                { id: "root", component: "Column", children: ["words"] },
                { id: "words", component: "Text", text: "Only inline" },
              ],
            },
          },
        ]}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Only inline")).toBeTruthy());
  expect(onLayoutError).not.toHaveBeenCalled();
});

test("a createSurface with an inline unknown root draws the bundled one", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: [
        {
          version: "1.0",
          createSurface: {
            surfaceId: "timers",
            catalogId: "heem.local:catalog/1",
            components: [{ id: "root", component: "NoSuchThing" }],
          },
        },
      ],
    },
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
});

test("a message with a sibling messages array draws the bundled one", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: [
        {
          version: "1.0",
          createSurface: {
            surfaceId: "timers",
            catalogId: "heem.local:catalog/1",
          },
        },
        {
          version: "1.0",
          updateComponents: {
            surfaceId: "timers",
            components: [{ id: "root", component: "Note", text: "hi" }],
          },
          messages: [
            {
              version: "1.0",
              updateComponents: {
                surfaceId: "timers",
                components: [{ id: "root", component: "NoSuchThing" }],
              },
            },
          ],
        },
      ],
    },
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
});

test("an unknown root that reaches rendering raises a layout error", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const onLayoutError = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <A2uiScreen
        skipStaticCheck
        onLayoutError={onLayoutError}
        dataModel={{}}
        layout={[
          {
            version: "1.0",
            createSurface: {
              surfaceId: "s",
              catalogId: "heem.local:catalog/1",
            },
          },
          {
            version: "1.0",
            updateComponents: {
              surfaceId: "s",
              components: [{ id: "root", component: "NoSuchThing" }],
            },
          },
        ]}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(onLayoutError).toHaveBeenCalled());
});

test("both bundled layouts with empty data draw, with no error", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  const cases = [
    { name: "timers", data: timersDataModel([], 0) },
    { name: "lists", data: listsDataModel([]) },
  ];
  for (const { name, data } of cases) {
    const onLayoutError = vi.fn();
    const view = render(
      <ReducedMotionProvider reduced>
        <A2uiScreen
          layout={bundledLayouts[name]?.a2ui_layout ?? []}
          dataModel={data}
          onLayoutError={onLayoutError}
        />
      </ReducedMotionProvider>,
    );
    await new Promise((resolve) => setTimeout(resolve, 250));
    expect(view.container.firstElementChild?.firstElementChild).toBeTruthy();
    expect(onLayoutError).not.toHaveBeenCalled();
    view.unmount();
  }
  expect(
    warn.mock.calls.filter((call) => String(call[0]).startsWith("A2UI layout")),
  ).toEqual([]);
});

test("a valid layout from the server draws, with no fall-back", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  const { bridge } = fakeBridge({
    "device_copy.layout_read": timersV3,
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() =>
    expect(screen.getByText("Timers from the server")).toBeTruthy(),
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
  expect(
    warn.mock.calls.filter((call) => String(call[0]).startsWith("A2UI layout")),
  ).toEqual([]);
});

test("a kept layout that throws while drawing draws the bundled one", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  vi.spyOn(console, "error").mockImplementation(() => {});
  // An open checklist whose items hold an empty entry throws when drawn.
  const { bridge } = fakeBridge({
    "device_copy.layout_read": {
      screen: "timers",
      layout_version: 9,
      a2ui_layout: [
        {
          version: "1.0",
          createSurface: {
            surfaceId: "timers",
            catalogId: "heem.local:catalog/1",
          },
        },
        {
          version: "1.0",
          updateComponents: {
            surfaceId: "timers",
            components: [
              {
                id: "root",
                component: "Checklist",
                title: "x",
                open: true,
                items: [null],
              },
            ],
          },
        },
      ],
    },
    "device_copy.timers_read": pastaTimers,
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
  expect(
    warn.mock.calls.some((call) =>
      String(call[0]).includes("could not be drawn"),
    ),
  ).toBe(true);
});

test("the lists screen draws from the lists of the device copy", async () => {
  const { bridge } = fakeBridge({
    "device_copy.lists_read": {
      lists: [
        {
          list_id: "g",
          list_name: "Groceries",
          list_kind: "checklist",
          may_change: true,
          shared_with: [],
          lines: [
            { item_id: "1", item_text: "Milk", ticked: false, added_at: 0 },
          ],
        },
        {
          list_id: "w",
          list_name: "Wi-Fi password",
          list_kind: "note",
          may_change: true,
          shared_with: [],
          lines: [
            {
              item_id: "2",
              item_text: "On the fridge",
              ticked: false,
              added_at: 0,
            },
          ],
        },
      ],
    },
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="lists" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() =>
    expect(screen.getAllByText("Groceries").length).toBeGreaterThan(0),
  );
  expect(screen.getByText("1 item")).toBeTruthy();
  // Household lists are grouped under their label.
  expect(screen.getByText("Household")).toBeTruthy();
  // The note's own row, and the long list's line that names it.
  expect(screen.getAllByText("Wi-Fi password").length).toBeGreaterThan(0);
});

test("Stop on a ringing timer acknowledges the ring notification", async () => {
  const { bridge, sent, emit } = fakeBridge({
    "device_copy.timers_read": {
      timers: [
        {
          timer: {
            timer_id: "t1",
            kind: "timer",
            label: "Pasta",
            set_on: "d1",
            repeat_days: [],
          },
          state: "running",
        },
      ],
    },
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
  emit("notifications.delivered", {
    notification: {
      notification_id: "n9",
      section: "needs_attention",
      seen_by: [],
      timer_ring: { timer_id: "t1", due_at: 1 },
    },
  });
  await waitFor(() => expect(screen.getByText("Stop")).toBeTruthy());
  screen.getByText("Stop").click();
  await waitFor(() =>
    expect(sent).toEqual([
      [
        "notifications.acted",
        { notification_id: "n9", action: { type: "acknowledge" } },
      ],
    ]),
  );
});

test("a ring delivered before the screen opened is replayed and can be stopped", async () => {
  const { bridge, sent } = fakeBridge({
    "device_copy.timers_read": {
      timers: [
        {
          timer: {
            timer_id: "t1",
            kind: "timer",
            label: "Pasta",
            set_on: "d1",
            repeat_days: [],
          },
          state: "running",
        },
      ],
    },
  });
  // Like the notification hub: hold the message, replay it to a later reader.
  const earlier = {
    notification: {
      notification_id: "n-early",
      section: "needs_attention",
      seen_by: [],
      timer_ring: { timer_id: "t1", due_at: 1 },
    },
  };
  const plainOn = bridge.on.bind(bridge);
  const replaying = {
    ...bridge,
    send: bridge.send.bind(bridge),
    request: bridge.request.bind(bridge),
    on: (type: string, listener: (body: unknown) => void) => {
      if (type === "notifications.delivered") listener(earlier);
      return (plainOn as (t: string, l: (b: unknown) => void) => () => void)(
        type,
        listener,
      );
    },
  } as unknown as Bridge;
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={replaying} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Stop")).toBeTruthy());
  screen.getByText("Stop").click();
  await waitFor(() =>
    expect(sent).toEqual([
      [
        "notifications.acted",
        { notification_id: "n-early", action: { type: "acknowledge" } },
      ],
    ]),
  );
});

test("Stop acts on the latest open ring of the timer", async () => {
  const { bridge, sent, emit } = fakeBridge({
    "device_copy.timers_read": {
      timers: [
        {
          timer: {
            timer_id: "t1",
            kind: "timer",
            label: "Pasta",
            set_on: "d1",
            repeat_days: [],
          },
          state: "running",
        },
      ],
    },
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
  for (const [id, dueAt] of [
    ["n-old", 1],
    ["n-new", 2],
  ] as const) {
    emit("notifications.delivered", {
      notification: {
        notification_id: id,
        section: "needs_attention",
        seen_by: [],
        timer_ring: { timer_id: "t1", due_at: dueAt },
      },
    });
  }
  await waitFor(() => expect(screen.getByText("Stop")).toBeTruthy());
  screen.getByText("Stop").click();
  await waitFor(() =>
    expect(sent).toEqual([
      [
        "notifications.acted",
        { notification_id: "n-new", action: { type: "acknowledge" } },
      ],
    ]),
  );
});

test("Snooze on a ringing alarm names a time 10 minutes from now", async () => {
  const { bridge, sent, emit } = fakeBridge({
    "device_copy.timers_read": {
      timers: [
        {
          timer: {
            timer_id: "a1",
            kind: "alarm",
            label: "Wake up",
            set_on: "d1",
            minute_of_day: 420,
            repeat_days: [],
          },
          state: "ringing",
        },
      ],
    },
  });
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen screen="timers" bridge={bridge} />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Wake up")).toBeTruthy());
  emit("notifications.delivered", {
    notification: {
      notification_id: "n8",
      section: "needs_attention",
      seen_by: [],
      timer_ring: { timer_id: "a1", due_at: 1 },
    },
  });
  await waitFor(() => expect(screen.getByText("Snooze")).toBeTruthy());
  const before = Date.now();
  screen.getByText("Snooze").click();
  await waitFor(() => expect(sent).toHaveLength(1));
  const [name, body] = sent[0] as [
    string,
    { action: { type: string; until: number } },
  ];
  expect(name).toBe("notifications.acted");
  expect(body.action.type).toBe("snooze");
  expect(body.action.until).toBeGreaterThanOrEqual(before + 600_000);
  expect(body.action.until).toBeLessThan(before + 600_000 + 5_000);
});

test("Pause on a running timer reaches the caller's onAction with the timer id", async () => {
  const { bridge, sent } = fakeBridge({});
  const onAction = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen
        screen="timers"
        bridge={bridge}
        dataModel={timersDataModel(
          [
            {
              timer: {
                timer_id: "t1",
                kind: "timer",
                label: "Pasta",
                set_on: "d1",
                repeat_days: [],
                next_due_at: Date.now() + 60_000,
              },
              state: "running",
              switched_on: true,
            },
          ],
          Date.now(),
        )}
        onAction={onAction}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pause")).toBeTruthy());
  screen.getByText("Pause").click();
  await waitFor(() =>
    expect(onAction).toHaveBeenCalledWith("timer.pause", { timer_id: "t1" }),
  );
  // The caller owns the action: nothing goes to the ring notifications.
  expect(sent).toEqual([]);
});

test("the list layout draws a checklist, ticks name the line, and a note draws its text", async () => {
  const { bridge } = fakeBridge({});
  const onAction = vi.fn();
  const groceries = {
    list_id: "g",
    list_name: "Groceries",
    list_kind: "checklist",
    may_make_private: false,
    shared_by_owner: false,
    may_change: true,
    shared_with: [],
    lines: [
      { item_id: "i1", item_text: "Milk", ticked: false, added_at: 0 },
      { item_id: "i2", item_text: "Bread", ticked: true, added_at: 0 },
    ],
  };
  const view = render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen
        screen="list"
        bridge={bridge}
        dataModel={listDataModel(groceries)}
        onAction={onAction}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Milk")).toBeTruthy());
  expect(screen.getByText("Bread")).toBeTruthy();
  expect(screen.getByText("Add an item")).toBeTruthy();
  screen.getByLabelText("Milk").click();
  await waitFor(() =>
    expect(onAction).toHaveBeenCalledWith("list.item_toggle", {
      list_id: "g",
      item_id: "i1",
    }),
  );
  view.unmount();

  render(
    <ReducedMotionProvider reduced>
      <BundledLayoutScreen
        screen="list"
        bridge={bridge}
        dataModel={listDataModel({
          ...groceries,
          list_id: "w",
          list_name: "Wi-Fi code",
          list_kind: "note",
          lines: [
            {
              item_id: "n1",
              item_text: "Network: heem",
              ticked: false,
              added_at: 0,
            },
            {
              item_id: "n2",
              item_text: "Password: 4482",
              ticked: false,
              added_at: 0,
            },
          ],
        })}
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText(/Network: heem/)).toBeTruthy());
  expect(screen.getByText(/Password: 4482/)).toBeTruthy();
});
