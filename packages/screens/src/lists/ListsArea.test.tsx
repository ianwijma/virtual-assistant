// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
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
        return reply("device_copy.lists", { lists, ended_shares });
      if (type === "device_copy.people_read")
        return reply("device_copy.people", { people });
      sent.push([type, body]);
      return reply(answer, {});
    },
    on: () => () => {},
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;
  const show = (openListId?: string, connected = true) =>
    render(
      <ReducedMotionProvider reduced>
        <ListsArea
          bridge={bridge}
          now={0}
          widthClass="narrow"
          openListId={openListId}
          connected={connected}
        />
      </ReducedMotionProvider>,
    );
  return { sent, show };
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
  const ended = [{ owner: "alex", list_name: "Gift ideas" }];
  const { sent, show } = sharingCore([groceries], "", ended);
  const view = show();
  await waitFor(() =>
    expect(
      screen.getByText("Alex stopped sharing “Gift ideas” with you."),
    ).toBeTruthy(),
  );
  view.unmount();
  expect(sent).toEqual([["device_copy.ended_shares_seen", {}]]);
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
