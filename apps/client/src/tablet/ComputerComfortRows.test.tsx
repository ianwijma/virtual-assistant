// @vitest-environment jsdom

import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ComputerComfortRows } from "./ComputerComfortRows";
import {
  type ComfortRow,
  type ComputerComfort,
  KEEP_CHOSEN_MS,
  READ_EVERY_MS,
} from "./computerComfort";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

/** A computer whose calls to set something end when the test says so. */
function fakeComputer(now: ComputerComfort | null) {
  const ends: (() => void)[] = [];
  const computer = {
    now,
    set: vi.fn(
      (_row: ComfortRow, _percent: number) =>
        new Promise<void>((resolve) => ends.push(resolve)),
    ),
    read: async () => computer.now,
    endSet: () => act(async () => ends.shift()?.()),
  };
  return computer;
}

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const slider = (name: string) =>
  screen.getByRole<HTMLInputElement>("slider", { name });
const drag = (name: string, percent: number) =>
  fireEvent.change(slider(name), { target: { value: String(percent) } });

test("the sliders follow a change made outside Heem", async () => {
  const computer = fakeComputer({ volume_percent: 60, brightness_percent: 40 });
  render(<ComputerComfortRows api={computer} />);
  await pass(0);
  expect(slider("Volume").value).toBe("60");
  computer.now = { volume_percent: 25, brightness_percent: 40 };
  await pass(READ_EVERY_MS);
  expect(slider("Volume").value).toBe("25");
  expect(slider("Brightness").value).toBe("40");
  expect(computer.set).not.toHaveBeenCalled();
});

test("a fast drag sends one value at a time, and the last one", async () => {
  const computer = fakeComputer({ volume_percent: 60, brightness_percent: 40 });
  render(<ComputerComfortRows api={computer} />);
  await pass(0);
  for (const percent of [50, 40, 30, 20]) drag("Volume", percent);
  expect(computer.set.mock.calls).toEqual([["volume_percent", 50]]);
  // A reading from before the computer was done does not move the slider.
  await pass(KEEP_CHOSEN_MS + READ_EVERY_MS);
  expect(slider("Volume").value).toBe("20");
  await computer.endSet();
  expect(computer.set.mock.calls).toEqual([
    ["volume_percent", 50],
    ["volume_percent", 20],
  ]);
});

test("a screen that cannot be set has its slider off, with the reason", async () => {
  const computer = fakeComputer({
    volume_percent: 60,
    brightness_percent: null,
  });
  render(<ComputerComfortRows api={computer} />);
  await pass(0);
  expect(slider("Volume").disabled).toBe(false);
  expect(slider("Brightness").disabled).toBe(true);
  screen.getByText(
    "Heem cannot set this screen. Use the buttons on the screen.",
  );
});

test("a computer Heem cannot set has no rows", async () => {
  render(<ComputerComfortRows api={fakeComputer(null)} />);
  await pass(0);
  expect(screen.queryByRole("slider")).toBeNull();
});
