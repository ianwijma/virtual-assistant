// @vitest-environment jsdom

import type { Bridge, HouseholdList } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { SAVE_WAIT_MS } from "../saving/useFormSave";
import { saveNote } from "./saveNote";
import { TextSheet } from "./TextSheet";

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
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("a line whose answer came late is not added again, and gets its newer words", async () => {
  vi.useFakeTimers();
  const sent: [string, unknown][] = [];
  let answerAdd = () => {};
  const saved = {
    type: "device_copy.list_saved",
    body: { saved: true, list_id: "n", item_id: "made" },
  };
  const bridge = {
    request: (type: string, body: unknown) => {
      sent.push([type, body]);
      return type === "device_copy.list_item_add"
        ? new Promise((resolve) => {
            answerAdd = () => resolve(saved);
          })
        : Promise.resolve(saved);
    },
  } as unknown as Bridge;
  const list = {
    list_id: "n",
    list_name: "Plans",
    list_kind: "note",
    may_make_private: false,
    shared_by_owner: false,
    may_change: true,
    shared_with: [],
    lines: [],
  } as HouseholdList;
  const edit = (text: string) => ({
    name: "Plans",
    kind: "note",
    items: [{ key: "new-late", text, ticked: false }],
  });

  const first = saveNote(bridge, list, edit("Card"), []);
  await vi.advanceTimersByTimeAsync(SAVE_WAIT_MS);
  expect((await first).saved).toBe(false);
  answerAdd();
  const second = await saveNote(bridge, list, edit("Card for Dad"), []);
  expect(second).toMatchObject({ saved: true, items: [{ itemId: "made" }] });
  expect(sent).toEqual([
    ["device_copy.list_item_add", { list_id: "n", item_text: "Card" }],
    [
      "device_copy.list_item_change",
      { list_id: "n", item_id: "made", item_text: "Card for Dad" },
    ],
  ]);
});

test("the old name typed again while a rename is saved is asked about", async () => {
  let answer = (_: boolean) => {};
  const onClose = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <TextSheet
        open
        title="Rename list"
        fieldLabel="Name"
        initial="Shopping"
        onClose={onClose}
        onSave={() =>
          new Promise((resolve) => {
            answer = resolve;
          })
        }
      />
    </ReducedMotionProvider>,
  );
  const type = (value: string) =>
    fireEvent.change(screen.getByLabelText("Name"), { target: { value } });
  type("Groceries");
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  type("Shopping");
  await act(async () => answer(true));
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.keyDown(document, { key: "Escape" });
  expect(screen.getByText("Save your changes?")).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
});
