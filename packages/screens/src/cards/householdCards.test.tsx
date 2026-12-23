// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import {
  CardHost,
  ComposedCard,
  cardsCatalogId,
  ReducedMotionProvider,
} from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { householdCards } from "./householdCards";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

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

const pasta = {
  timer: {
    timer_id: "t1",
    kind: "timer",
    label: "Pasta",
    set_on: "d1",
    ring_on: "d1",
    duration_ms: 600_000,
    repeat_days: [],
    next_due_at: Date.now() + 600_000,
  },
  state: "running",
};

const note = {
  list_id: "n1",
  list_name: "Saturday plans",
  list_kind: "note",
  may_make_private: false,
  lines: [
    { item_id: "i1", item_text: "Swimming", ticked: false, added_at: 0 },
    { item_id: "i2", item_text: "Lunch", ticked: false, added_at: 0 },
    { item_id: "i3", item_text: "Bins out", ticked: false, added_at: 0 },
  ],
};

const groceries = {
  ...note,
  list_id: "g",
  list_name: "Groceries",
  list_kind: "checklist",
  lines: [{ item_id: "m", item_text: "Milk", ticked: false, added_at: 0 }],
};

/** A composed card with one component, on a bridge that holds these. */
function show(component: string, id: Record<string, string>) {
  const sent: [string, unknown][] = [];
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return 0;
    },
    request: async (type: string): Promise<Envelope> => {
      const bodies: Record<string, [string, unknown]> = {
        "device_copy.timers_read": ["device_copy.timers", { timers: [pasta] }],
        "device_copy.lists_read": [
          "device_copy.lists",
          { lists: [note, groceries] },
        ],
        "device_copy.people_read": ["device_copy.people", { people: [] }],
        "device_copy.identity_read": [
          "device_copy.identity",
          { device_id: "d1" },
        ],
      };
      const [reply, body] = bodies[type] ?? ["none", {}];
      return { type: reply, id: 1, body };
    },
    on: () => () => {},
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;
  const messages = [
    {
      version: "1.0",
      createSurface: {
        surfaceId: "card-1",
        components: [
          { id: "root", component, "@catalogId": cardsCatalogId, ...id },
        ],
        dataModel: {},
      },
    },
  ];
  const parts = { householdCard: householdCards(bridge) };
  render(
    <ReducedMotionProvider reduced>
      <CardHost parts={parts}>
        <ComposedCard messages={messages} />
      </CardHost>
    </ReducedMotionProvider>,
  );
  return sent;
}

const press = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole("button", { name }));

test("a timer card pauses the real timer", async () => {
  const sent = show("TimerCard", { timer_id: "t1" });
  await screen.findByText("Pasta");
  press("Pause");
  expect(sent).toEqual([["device_copy.timer_pause", { timer_id: "t1" }]]);
});

test("an id that leads nowhere says so after the wait for the sync", async () => {
  vi.useFakeTimers();
  show("Checklist", { list_id: "someone-elses" });
  await act(() => vi.advanceTimersByTimeAsync(4000));
  expect(screen.queryByText("This is no longer there.")).toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(1500));
  expect(screen.getByText("This is no longer there.")).toBeTruthy();
});

test("a tick on a checklist card ticks the line", async () => {
  const sent = show("Checklist", { list_id: "g" });
  await screen.findByText("Groceries");
  press(/Groceries/);
  fireEvent.click(await screen.findByLabelText("Milk"));
  expect(sent).toContainEqual([
    "device_copy.list_item_change",
    { list_id: "g", item_id: "m", ticked: true },
  ]);
});

test("a note edited in two lines sends two changes", async () => {
  const sent = show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  fireEvent.change(await screen.findByLabelText("Text"), {
    target: { value: "Swimming at 10\nLunch\nBins out\nCard for Dad" },
  });
  press("Save");
  await waitFor(() =>
    expect(sent).toEqual([
      [
        "device_copy.list_item_change",
        { list_id: "n1", item_id: "i1", item_text: "Swimming at 10" },
      ],
      [
        "device_copy.list_item_add",
        { list_id: "n1", item_text: "Card for Dad" },
      ],
    ]),
  );
});
