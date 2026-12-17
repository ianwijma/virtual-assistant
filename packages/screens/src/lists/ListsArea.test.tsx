// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { bundledLayouts } from "../../layouts";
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
  lines: [
    { item_id: "i1", item_text: "Milk", ticked: false, added_at: 0 },
    { item_id: "i2", item_text: "Bread", ticked: true, added_at: 0 },
  ],
};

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
