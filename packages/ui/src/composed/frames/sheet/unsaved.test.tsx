// @vitest-environment jsdom

import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { Button } from "../../../core/button/Button";
import { ReducedMotionProvider } from "../../../motion";
import { dropSheets, leaveSheets, sheetsHoldInput } from "./open-sheets";
import { Sheet, SheetLayer } from "./Sheet";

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
afterEach(cleanup);

/** A sheet that says nothing of its input, as a new one of another thread. */
function Form({ onStart }: { onStart: () => void }) {
  const [open, setOpen] = useState(true);
  const [name, setName] = useState("");
  const close = () => setOpen(false);
  return (
    <SheetLayer open={open} onDismiss={close}>
      <Sheet
        title="New timer"
        onClose={close}
        actions={
          <Button
            kind="primary"
            onClick={() => {
              onStart();
              close();
            }}
          >
            Start
          </Button>
        }
      >
        <input
          aria-label="Name"
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
      </Sheet>
    </SheetLayer>
  );
}

const question = () => screen.queryByText("Save your changes?");
const field = () => screen.queryByLabelText<HTMLInputElement>("Name");
const press = (name: string) =>
  fireEvent.click(screen.getAllByRole("button", { name }).at(-1) as Element);
const pressEscape = () => fireEvent.keyDown(document, { key: "Escape" });

function show() {
  const onStart = vi.fn();
  render(
    <ReducedMotionProvider reduced>
      <Form onStart={onStart} />
    </ReducedMotionProvider>,
  );
  return onStart;
}
const type = (value: string) =>
  fireEvent.change(field() as Element, { target: { value } });

test("a sheet nobody typed in closes without a question", () => {
  show();
  pressEscape();
  expect(question()).toBeNull();
  expect(field()).toBeNull();
});

test("typed words are asked about, also by the X, and Stay keeps them", () => {
  show();
  type("Pizza");
  pressEscape();
  expect(question()).toBeTruthy();
  expect(screen.getByText("New timer has changed.")).toBeTruthy();
  press("Stay");
  expect(field()?.value).toBe("Pizza");
  press("Close");
  press("Discard");
  expect(field()).toBeNull();
});

test("another screen waits for the answer; the sheet's own word does its own work", () => {
  const onStart = show();
  type("Pizza");
  const go = vi.fn();
  act(() => leaveSheets(go));
  expect(go).not.toHaveBeenCalled();
  press("Start");
  expect(onStart).toHaveBeenCalledTimes(1);
  expect(go).toHaveBeenCalledTimes(1);
  expect(field()).toBeNull();
});

test("a sign-out takes the words away without a question", () => {
  show();
  type("Pizza");
  expect(sheetsHoldInput()).toBe(true);
  act(() => dropSheets());
  expect(question()).toBeNull();
  expect(field()).toBeNull();
  expect(sheetsHoldInput()).toBe(false);
});
