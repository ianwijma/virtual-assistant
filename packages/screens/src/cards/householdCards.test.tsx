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
  shared_by_owner: false,
  may_change: true,
  shared_with: [],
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
  const core = {
    lists: [note, groceries],
    /** The write that is not saved. */
    refuses: "",
    changed: () => {},
  };
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return 0;
    },
    request: async (type: string, body: unknown): Promise<Envelope> => {
      if (/^device_copy\.list_(item|rename|kind|create)/.test(type)) {
        sent.push([type, body]);
        const saved = type !== core.refuses;
        return {
          type: "device_copy.list_saved",
          id: 1,
          body: { saved, list_id: "n1", item_id: "new" },
        };
      }
      const bodies: Record<string, [string, unknown]> = {
        "device_copy.timers_read": ["device_copy.timers", { timers: [pasta] }],
        "device_copy.lists_read": ["device_copy.lists", { lists: core.lists }],
        "device_copy.people_read": ["device_copy.people", { people: [] }],
        "device_copy.identity_read": [
          "device_copy.identity",
          { device_id: "d1" },
        ],
      };
      const [reply, replyBody] = bodies[type] ?? ["none", {}];
      return { type: reply, id: 1, body: replyBody };
    },
    on: (type: string, listener: () => void) => {
      if (type === "device_copy.lists_changed") core.changed = listener;
      return () => {};
    },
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
  return Object.assign(sent, { core });
}

const press = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole("button", { name }));

test("a timer card pauses the real timer", async () => {
  const sent = show("TimerCard", { timer_id: "t1" });
  await screen.findByText("Pasta");
  press("Pause");
  expect([...sent]).toEqual([["device_copy.timer_pause", { timer_id: "t1" }]]);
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
    expect([...sent]).toEqual([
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

test("a save keeps what others changed while the note was edited", async () => {
  const sent = show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  const field = await screen.findByLabelText("Text");
  const theirs = { ...note.lines[0], item_id: "i4", item_text: "Call Sam" };
  sent.core.lists = [
    { ...note, list_name: "Sunday", lines: [...note.lines, theirs] },
  ];
  await act(async () => sent.core.changed());
  fireEvent.change(field, { target: { value: "Swimming\nLunch" } });
  press("Save");
  await waitFor(() => expect(screen.queryByLabelText("Text")).toBeNull());
  expect([...sent]).toEqual([
    ["device_copy.list_item_remove", { list_id: "n1", item_id: "i3" }],
  ]);
});

test("a change of kind or a delete elsewhere leaves the words, and Save then makes a new note", async () => {
  const sent = show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  const field = await screen.findByLabelText<HTMLTextAreaElement>("Text");
  fireEvent.change(field, { target: { value: "Swimming\nCard for Dad" } });
  sent.core.lists = [{ ...note, list_kind: "checklist" }];
  await act(async () => sent.core.changed());
  expect(field.isConnected).toBe(true);
  sent.core.lists = [];
  await act(async () => sent.core.changed());
  expect(field.isConnected).toBe(true);
  expect(field.value).toBe("Swimming\nCard for Dad");
  press("Save");
  await waitFor(() => expect(screen.queryByLabelText("Text")).toBeNull());
  expect([...sent]).toEqual([
    [
      "device_copy.list_create",
      { list_name: "Saturday plans", list_kind: "note", private: false },
    ],
    ["device_copy.list_item_add", { list_id: "n1", item_text: "Swimming" }],
    ["device_copy.list_item_add", { list_id: "n1", item_text: "Card for Dad" }],
  ]);
});

test.each([
  ["You can only look at this note now.", [{ may_change: false }]],
  ["This note is not shared with you any more.", []],
])(
  "words typed in a note of somebody else stay to copy: %s",
  async (why, now) => {
    const sent = show("Note", { list_id: "n1" });
    const theirs = { ...note, shared_by_owner: true };
    sent.core.lists = [theirs];
    await act(async () => sent.core.changed());
    await screen.findByText("Saturday plans");
    press("Edit");
    const field = await screen.findByLabelText<HTMLTextAreaElement>("Text");
    fireEvent.change(field, { target: { value: "Card for Dad" } });
    sent.core.lists = now.map((change) => ({ ...theirs, ...change }));
    await act(async () => sent.core.changed());
    expect(screen.getByText(new RegExp(why))).toBeTruthy();
    expect(field.value).toBe("Card for Dad");
    expect(field.readOnly).toBe(true);
    const save = screen.getByRole<HTMLButtonElement>("button", {
      name: "Save",
    });
    expect(save.disabled).toBe(true);
    press("Save");
    expect([...sent]).toEqual([]);
  },
);

test("an edited line that was deleted meanwhile comes back", async () => {
  const sent = show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  const field = await screen.findByLabelText("Text");
  sent.core.lists = [{ ...note, lines: note.lines.slice(1) }];
  await act(async () => sent.core.changed());
  fireEvent.change(field, {
    target: { value: "Swimming at 10\nLunch\nBins out" },
  });
  press("Save");
  await waitFor(() => expect(screen.queryByLabelText("Text")).toBeNull());
  expect([...sent]).toEqual([
    [
      "device_copy.list_item_add",
      { list_id: "n1", item_text: "Swimming at 10" },
    ],
  ]);
});

test("a note turned into a checklist: ticks, pasted lines and a new item are saved", async () => {
  const sent = show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  await screen.findByLabelText("Text");
  fireEvent.click(screen.getByRole("radio", { name: "Checklist" }));
  fireEvent.click(await screen.findByLabelText("Done: Lunch"));
  // Two pasted lines: the item gets the first, the other is a new one.
  fireEvent.change(screen.getByLabelText("Item 3"), {
    target: { value: "Bins out\nCard for Dad" },
  });
  // Typed, and Save pressed without Enter.
  fireEvent.change(screen.getByLabelText("Add an item"), {
    target: { value: "Call Sam" },
  });
  press("Save");
  await waitFor(() => expect(sent).toHaveLength(4));
  expect([...sent]).toEqual([
    [
      "device_copy.list_item_change",
      { list_id: "n1", item_id: "i2", ticked: true },
    ],
    ["device_copy.list_item_add", { list_id: "n1", item_text: "Card for Dad" }],
    ["device_copy.list_item_add", { list_id: "n1", item_text: "Call Sam" }],
    ["device_copy.list_kind_change", { list_id: "n1", list_kind: "checklist" }],
  ]);
});

const turnInto = (name: string) =>
  fireEvent.click(screen.getByRole("radio", { name }));

/** The items of the open editor, a ticked one with an x before it. */
const shownItems = () =>
  screen.getAllByLabelText<HTMLTextAreaElement>(/^Item /).map((field) => {
    const done = screen.getByLabelText<HTMLInputElement>(
      `Done: ${field.value}`,
    );
    return `${done.checked ? "x " : ""}${field.value}`;
  });

test("ticks go with their words when the checklist is a note again", async () => {
  const sent = show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  await screen.findByLabelText("Text");
  turnInto("Checklist");
  fireEvent.click(await screen.findByLabelText("Done: Swimming"));
  turnInto("Note");
  expect(screen.getByText(/The ticks are kept/)).toBeTruthy();
  const write = (value: string) => {
    fireEvent.change(screen.getByLabelText("Text"), { target: { value } });
    turnInto("Checklist");
  };
  // Another order, a reworded line, and a new one above.
  write("Lunch\nBins out\nSwimming");
  expect(shownItems()).toEqual(["Lunch", "Bins out", "x Swimming"]);
  turnInto("Note");
  write("Lunch\nBins out\nSwimming at 10");
  expect(shownItems()).toEqual(["Lunch", "Bins out", "x Swimming at 10"]);
  turnInto("Note");
  write("Swimming at 10\nMilk\nLunch\nBins out");
  expect(shownItems()).toEqual([
    "x Swimming at 10",
    "Milk",
    "Lunch",
    "Bins out",
  ]);
  turnInto("Note");
  write("Milk\nSwimming at 10\nLunch\nBins out");
  press("Save");
  await waitFor(() =>
    expect(sent.at(-1)?.[0]).toBe("device_copy.list_kind_change"),
  );
  // The words moved on to another line, and the tick with them.
  expect(sent).toContainEqual([
    "device_copy.list_item_change",
    {
      list_id: "n1",
      item_id: "i3",
      item_text: "Swimming at 10",
      ticked: true,
    },
  ]);
});

test("no word is lost to a line break, and a held Backspace stops at its item", async () => {
  show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  await screen.findByLabelText("Text");
  turnInto("Checklist");
  const item = (place: number) => screen.getByLabelText(`Item ${place}`);
  const type = (place: number, value: string) =>
    fireEvent.change(item(place), { target: { value } });
  type(2, "ab");
  // Enter as some phones tell it, also within the word.
  type(2, "a\nb");
  expect(shownItems()).toEqual(["Swimming", "ab", "Bins out"]);
  // The keyboard corrects the word in the same event.
  type(2, "abc\n");
  expect(shownItems()).toEqual(["Swimming", "abc", "Bins out"]);
  // One character longer, and pasted over all of the words.
  type(2, "x\nyz");
  expect(shownItems()).toEqual(["Swimming", "x", "Bins out", "yz"]);
  // Words that wait in the last row stay there when lines are pasted above.
  const adds = screen.getByLabelText<HTMLTextAreaElement>("Add an item");
  fireEvent.change(adds, { target: { value: "Milk" } });
  type(1, "Swimming\nTowel");
  expect(adds.value).toBe("Milk");
  fireEvent.keyDown(adds, { key: "Enter" });
  expect(adds.value).toBe("");
  expect(shownItems().slice(3)).toEqual(["yz", "Towel", "Milk"]);

  type(2, "");
  fireEvent.keyDown(item(2), { key: "Backspace", repeat: true });
  expect(screen.getAllByLabelText(/^Item /)).toHaveLength(6);
  fireEvent.keyDown(item(2), { key: "Backspace" });
  expect(shownItems().slice(0, 2)).toEqual(["Swimming", "Bins out"]);
  // Still held: the key takes nothing of the row it comes to.
  for (const row of [item(1), adds])
    expect(fireEvent.keyDown(row, { key: "Backspace", repeat: true })).toBe(
      false,
    );
});

test("a tick made elsewhere meanwhile goes with its words", async () => {
  const sent = show("Note", { list_id: "n1" });
  await screen.findByText("Saturday plans");
  press("Edit");
  const field = await screen.findByLabelText("Text");
  const [swimming, ...others] = note.lines;
  sent.core.lists = [
    { ...note, lines: [{ ...swimming, ticked: true }, ...others] } as never,
  ];
  await act(async () => sent.core.changed());
  // A new line above, and the ticked one reworded.
  fireEvent.change(field, {
    target: { value: "Milk\nSwimming at 10\nLunch\nBins out" },
  });
  press("Save");
  await waitFor(() => expect(sent).toHaveLength(4));
  expect([...sent]).toEqual([
    [
      "device_copy.list_item_change",
      { list_id: "n1", item_id: "i1", item_text: "Milk", ticked: false },
    ],
    [
      "device_copy.list_item_change",
      {
        list_id: "n1",
        item_id: "i2",
        item_text: "Swimming at 10",
        ticked: true,
      },
    ],
    [
      "device_copy.list_item_change",
      { list_id: "n1", item_id: "i3", item_text: "Lunch" },
    ],
    ["device_copy.list_item_add", { list_id: "n1", item_text: "Bins out" }],
  ]);
});

test("a save stops at a write that fails and keeps what was typed", async () => {
  const sent = show("Note", { list_id: "n1" });
  sent.core.refuses = "device_copy.list_item_change";
  await screen.findByText("Saturday plans");
  press("Edit");
  const field = await screen.findByLabelText<HTMLTextAreaElement>("Text");
  const typed = "Swim\nDinner\nBins out";
  fireEvent.change(field, { target: { value: typed } });
  press("Save");
  await screen.findByText(/Not everything was saved/);
  expect(sent).toHaveLength(1);
  expect(field.value).toBe(typed);
});
