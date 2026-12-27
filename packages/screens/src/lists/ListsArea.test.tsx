// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { bundledLayouts } from "../../layouts";
import { fakeCore } from "../quiet/fakeCore";
import { QuietProvider } from "../quiet/QuietProvider";
import { ListsArea } from "./ListsArea";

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

test("an empty checklist says so, and a waiting note has its mark", async () => {
  const empty = { ...groceries, lines: [] };
  const note = {
    ...groceries,
    list_id: "n",
    list_name: "Wifi",
    list_kind: "note",
  };
  const core = fakeCore({
    "device_copy.layout_read": (body) =>
      bundledLayouts[(body as { screen: string }).screen],
    "device_copy.lists_read": () => ({ lists: [empty, note] }),
    "device_copy.people_read": () => ({ people: [] }),
  });
  const area = (openListId: string) => (
    <ReducedMotionProvider reduced>
      <QuietProvider bridge={core.bridge}>
        <ListsArea
          key={openListId}
          bridge={core.bridge}
          now={0}
          widthClass="narrow"
          onPin={() => {}}
          openListId={openListId}
        />
      </QuietProvider>
    </ReducedMotionProvider>
  );
  const view = render(area("g"));
  await waitFor(() =>
    expect(screen.getByText("Nothing on this list yet.")).toBeTruthy(),
  );
  view.rerender(area("n"));
  await core.stop();
  await core.keep("list:n/item:i1");
  await waitFor(() => expect(screen.getByText("Waiting to send")).toBeTruthy());
});

const people = [
  { person_id: "alex", name: "Alex", has_photo: false },
  { person_id: "sam", name: "Sam", has_photo: false },
];

/** A core that holds these lists, and answers a share or its end with `answer`. */
function sharingCore(lists: unknown[], answer: string, ended_shares = [{}]) {
  const sent: [string, unknown][] = [];
  const core = { lists, people, ended_shares, answers: true };
  const listeners: Record<string, () => void> = {};
  /** Each gives the answer that a request waits for, without `answers`. */
  const waiting: (() => void)[] = [];
  /** The core holds something else now, and tells the page. */
  const change = (what: "lists" | "people", now: Partial<typeof core>) =>
    act(async () => {
      Object.assign(core, now);
      listeners[`device_copy.${what}_changed`]?.();
    });
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return 0;
    },
    request: async (type: string, body: unknown): Promise<Envelope> => {
      const reply = (as: string, held: unknown) => ({
        type: as,
        id: 1,
        body: held,
      });
      if (type === "device_copy.layout_read") {
        const name = (body as { screen: string }).screen;
        return reply("device_copy.layout", bundledLayouts[name]);
      }
      if (type === "device_copy.lists_read")
        return reply("device_copy.lists", {
          lists: core.lists,
          ended_shares: core.ended_shares,
        });
      if (type === "device_copy.people_read")
        return reply("device_copy.people", { people: core.people });
      sent.push([type, body]);
      if (!core.answers)
        return new Promise((resolve) => {
          waiting.push(() => resolve(reply(answer, {})));
        });
      return reply(answer, {});
    },
    on: (type: string, listener: () => void) => {
      listeners[type] = listener;
      return () => {};
    },
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;
  const area = (openListId?: string, connected = true) => (
    <ReducedMotionProvider reduced>
      <ListsArea
        bridge={bridge}
        now={0}
        widthClass="narrow"
        openListId={openListId}
        connected={connected}
      />
    </ReducedMotionProvider>
  );
  const show = (openListId?: string, connected = true) =>
    render(area(openListId, connected));
  return { sent, show, area, core, change, waiting };
}

const openShareSheet = async () => {
  await waitFor(() => expect(screen.getByLabelText("List menu")).toBeTruthy());
  screen.getByLabelText("List menu").click();
  await waitFor(() => expect(screen.getByText("Share")).toBeTruthy());
  screen.getByText("Share").click();
  return waitFor(
    () => screen.getByLabelText("Share with Sam") as HTMLInputElement,
  );
};

test("a switch shares a private list, and goes back when it was not saved", async () => {
  const gifts = { ...groceries, owner: "alex" };
  const { sent, show } = sharingCore([gifts], "permission.denied", []);
  show("g");
  const toggle = await openShareSheet();
  // The owner is not somebody to share with.
  expect(screen.queryByLabelText("Share with Alex")).toBeNull();
  toggle.click();
  await waitFor(() =>
    expect(sent).toContainEqual([
      "lists.share",
      { list_id: "g", person_id: "sam", may_change: true },
    ]),
  );
  await waitFor(() =>
    expect(screen.getByText("That was not saved. Try again.")).toBeTruthy(),
  );
  expect(screen.queryByText("Can change")).toBeNull();

  // The core did not say yes to the household either: the sheet stays open.
  screen.getByLabelText("Share with the household").click();
  await waitFor(() =>
    expect(sent).toContainEqual(["device_copy.list_share", { list_id: "g" }]),
  );
  expect(screen.getByLabelText("Share with Sam")).toBeTruthy();
});

test("nothing is shared while home cannot be reached", async () => {
  const shared_with = [{ person_id: "sam", may_change: false }];
  const gifts = { ...groceries, owner: "alex", shared_with };
  const { show } = sharingCore([gifts], "enrolment.done", []);
  show("g", false);
  const toggle = await openShareSheet();
  expect(toggle.disabled).toBe(true);
  expect(screen.getByText("Can look")).toBeTruthy();
  expect(screen.getByText(/Home cannot be reached/)).toBeTruthy();
});

test("a list to look at takes no change, and the person takes it off", async () => {
  const theirs = {
    ...groceries,
    owner: "alex",
    shared_by_owner: true,
    may_change: false,
    shared_with: [{ person_id: "sam", may_change: false }],
  };
  const { sent, show } = sharingCore([theirs], "enrolment.done", []);
  show("g");
  await waitFor(() => expect(screen.getByText("Milk")).toBeTruthy());
  expect(screen.getByText(/Shared by Alex · You can look/)).toBeTruthy();
  expect(screen.queryByText("Add an item")).toBeNull();
  screen.getByLabelText("Milk").click();
  expect(sent).toEqual([]);
  screen.getByLabelText("List menu").click();
  await waitFor(() =>
    expect(screen.getByText("Remove from my lists")).toBeTruthy(),
  );
  expect(screen.queryByText("Rename")).toBeNull();
  screen.getByText("Remove from my lists").click();
  await waitFor(() =>
    expect(sent).toContainEqual([
      "lists.end_share",
      { list_id: "g", person_id: "sam" },
    ]),
  );
});

test("an ended share is told until the person leaves the lists", async () => {
  const gifts = { list_id: "x", owner: "alex", list_name: "Gift ideas" };
  const trip = { list_id: "y", owner: "alex", list_name: "Trip" };
  const { sent, show, area, change } = sharingCore([groceries], "", [gifts]);
  const view = show();
  await waitFor(() =>
    expect(
      screen.getByText("Alex stopped sharing “Gift ideas” with you."),
    ).toBeTruthy(),
  );
  // This one comes while an open list has the page, so it was not seen.
  view.rerender(area("g"));
  await change("lists", { ended_shares: [gifts, trip] });
  expect(screen.queryByText(/stopped sharing/)).toBeNull();
  view.unmount();
  expect(sent).toEqual([
    ["device_copy.ended_shares_seen", { list_ids: ["x"] }],
  ]);
});

test("a share that was not ended does not look ended, and says so", async () => {
  const shared_with = [{ person_id: "sam", may_change: true }];
  const gifts = { ...groceries, owner: "alex", shared_with };
  const { show, area, core, change } = sharingCore([gifts], "", []);
  core.answers = false;
  const view = show("g");
  const toggle = await openShareSheet();
  const isOn = () => toggle.getAttribute("aria-checked");
  expect(screen.getByLabelText("Sam, can change")).toBeTruthy();
  fireEvent.click(toggle);
  await waitFor(() => expect(isOn()).toBe("false"));
  // The connection goes before the answer comes: Sam still has the list.
  view.rerender(area("g", false));
  expect(isOn()).toBe("true");
  view.rerender(area("g"));
  expect(isOn()).toBe("true");
  expect(screen.getByText("That was not saved. Try again.")).toBeTruthy();

  // A newer state from home ends the wait for an answer as well.
  fireEvent.click(toggle);
  await waitFor(() => expect(isOn()).toBe("false"));
  const look = [{ person_id: "sam", may_change: false }];
  await change("lists", { lists: [{ ...gifts, shared_with: look }] });
  expect(isOn()).toBe("true");
  expect(screen.getByLabelText("Sam, can look")).toBeTruthy();
});

test("a saved switch waits for the copy, and an answer counts for its own press", async () => {
  const gifts = { ...groceries, owner: "alex" };
  const sharing = sharingCore([gifts], "enrolment.done", []);
  const { show, core, change, waiting } = sharing;
  core.answers = false;
  show("g");
  const toggle = await openShareSheet();
  const isOn = () => toggle.getAttribute("aria-checked");
  const shared = {
    ...gifts,
    shared_with: [{ person_id: "sam", may_change: true }],
  };
  vi.useFakeTimers();
  try {
    // On, and off again before home answered.
    await act(async () => toggle.click());
    await act(async () => toggle.click());
    expect(isOn()).toBe("false");
    await act(async () => waiting[0]?.());
    await change("lists", { lists: [shared] });
    expect(isOn()).toBe("false");
    // Home says yes, and the copy follows long after.
    await act(async () => waiting[1]?.());
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(isOn()).toBe("false");
    await change("lists", { lists: [gifts] });
    expect(isOn()).toBe("false");
    expect(screen.queryByText("That was not saved. Try again.")).toBeNull();
    // Nothing is held on to: what comes later shows.
    await change("lists", { lists: [shared] });
    expect(isOn()).toBe("true");
  } finally {
    vi.useRealTimers();
  }
});

test("the open share sheet reads the people again when home is back", async () => {
  const gifts = { ...groceries, owner: "alex" };
  const { show, area, core } = sharingCore([gifts], "", []);
  const view = show("g", false);
  await openShareSheet();
  core.people = [
    ...people,
    { person_id: "kim", name: "Kim", has_photo: false },
  ];
  view.rerender(area("g"));
  expect(await screen.findByLabelText("Share with Kim")).toBeTruthy();
});

test("somebody who joins the household comes in the open share sheet", async () => {
  const { show, change } = sharingCore(
    [{ ...groceries, owner: "alex" }],
    "",
    [],
  );
  show("g");
  await openShareSheet();
  const kim = { person_id: "kim", name: "Kim", has_photo: false };
  await change("people", { people: [...people, kim] });
  expect(screen.getByLabelText("Share with Kim")).toBeTruthy();
});

test("the menu of a held row goes with the share", async () => {
  // The menu hangs under a row that has a size, which jsdom does not give.
  const size = vi
    .spyOn(Element.prototype, "getBoundingClientRect")
    .mockReturnValue({ top: 0, left: 0, width: 300, height: 48 } as DOMRect);
  const theirs = {
    ...groceries,
    list_id: "s",
    list_name: "Gift ideas",
    owner: "alex",
    shared_by_owner: true,
    shared_with: [{ person_id: "sam", may_change: true }],
  };
  const { show, change } = sharingCore([groceries, theirs], "", []);
  show();
  await waitFor(() => expect(screen.getByText("Gift ideas")).toBeTruthy());
  fireEvent.contextMenu(screen.getByText("Gift ideas"));
  await waitFor(() =>
    expect(screen.getByText("Remove from my lists")).toBeTruthy(),
  );
  await change("lists", { lists: [groceries] });
  await waitFor(() =>
    expect(screen.queryByText("Remove from my lists")).toBeNull(),
  );
  expect(screen.queryByText("Gift ideas")).toBeNull();
  size.mockRestore();
});

test("ticking an item sends the change with the item's id", async () => {
  const sent: [string, unknown][] = [];
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return 0;
    },
    request: async (type: string, body: unknown): Promise<Envelope> => {
      if (type === "device_copy.layout_read") {
        const name = (body as { screen: string }).screen;
        return {
          type: "device_copy.layout",
          id: 1,
          body: bundledLayouts[name],
        };
      }
      if (type === "device_copy.lists_read") {
        return {
          type: "device_copy.lists",
          id: 1,
          body: { lists: [groceries] },
        };
      }
      return { type: "device_copy.people", id: 1, body: { people: [] } };
    },
    on: () => () => {},
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;

  render(
    <ReducedMotionProvider reduced>
      <ListsArea
        bridge={bridge}
        now={0}
        widthClass="narrow"
        onPin={() => {}}
        openListId="g"
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Milk")).toBeTruthy());
  screen.getByLabelText("Milk").click();
  await waitFor(() =>
    expect(sent).toContainEqual([
      "device_copy.list_item_change",
      { list_id: "g", item_id: "i1", ticked: true },
    ]),
  );
});
