// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { TimerRings } from "./TimerRings";
import type { ShownRing } from "./timerRinging";

afterEach(cleanup);

beforeAll(() => {
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
  // jsdom has the element only. As in a browser, closing gives focus back, and
  // taking an open one away does not.
  let before: Element | null = null;
  HTMLDialogElement.prototype.showModal = function () {
    before = document.activeElement;
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    if (this.isConnected && before instanceof HTMLElement) before.focus();
  };
});

const ring = (ringKey: string, changed: Partial<ShownRing> = {}) => ({
  ringKey,
  timerKind: "alarm" as const,
  label: "",
  time: "07:00",
  isMissed: false,
  needsTouch: false,
  ...changed,
});
const answers = { stop: vi.fn(), snooze: vi.fn() };
const show = (isHousehold: boolean, ...rings: ShownRing[]) => (
  <TimerRings rings={rings} isHousehold={isHousehold} answers={answers} />
);
const buttons = () =>
  screen.getAllByRole("button").map((button) => button.textContent);
const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));

test("on a personal page the newest ring has the whole screen, and a missed one a card", () => {
  const newest = ring("newest", { label: "Wake up", needsTouch: true });
  const { rerender } = render(show(false, newest, ring("older")));
  expect(screen.getByRole("dialog", { name: "Wake up" })).toBeTruthy();
  expect(screen.getByText("Touch the screen to hear it")).toBeTruthy();
  expect(document.activeElement?.textContent).toBe("Stop");
  press("Snooze");
  expect(answers.snooze).toHaveBeenCalledExactlyOnceWith("newest");

  rerender(show(false, ring("older")));
  expect(screen.getByRole("dialog", { name: "Alarm" })).toBeTruthy();
  expect(screen.queryByText("Touch the screen to hear it")).toBeNull();
  press("Stop");
  expect(answers.stop).toHaveBeenCalledExactlyOnceWith("older");

  rerender(show(false, ring("older", { isMissed: true })));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByText("Missed at 07:00")).toBeTruthy();
  expect(buttons()).toEqual(["Stop"]);
});

test("focus goes to Stop, and back to where it was once nothing rings", () => {
  const field = <input aria-label="Message" />;
  const { rerender } = render(
    <>
      {field}
      {show(false)}
    </>,
  );
  const input = screen.getByLabelText("Message");
  input.focus();
  rerender(
    <>
      {field}
      {show(false, ring("wake"))}
    </>,
  );
  expect(document.activeElement?.textContent).toBe("Stop");
  rerender(
    <>
      {field}
      {show(false)}
    </>,
  );
  expect(document.activeElement).toBe(input);
});

test("on a household page each ring has a card, and nothing covers the page", () => {
  render(
    show(
      true,
      ring("a", { label: "Pasta", timerKind: "timer", needsTouch: true }),
      ring("b", { isMissed: true }),
    ),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByText("Pasta")).toBeTruthy();
  expect(screen.getByText("07:00 · Touch the screen to hear it")).toBeTruthy();
  expect(screen.getByText("Missed at 07:00")).toBeTruthy();
  expect(buttons()).toEqual(["Snooze", "Stop", "Stop"]);
});
