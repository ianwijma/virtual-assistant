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

const speakers: ComputerComfort = {
  sound_output_name: "speakers",
  volume_percent: 60,
  brightness_percent: 40,
  on_separate_monitor: false,
};
const headset = { ...speakers, sound_output_name: "headset" };

/** A computer whose calls to set the volume end when the test says so. */
function fakeComputer(now: ComputerComfort | null) {
  const ends: ((done: boolean) => void)[] = [];
  const computer = {
    now,
    setVolume: vi.fn(
      (_output: string, _percent: number) =>
        new Promise<boolean>((resolve) => ends.push(resolve)),
    ),
    setBrightness: vi.fn(async (_percent: number) => {}),
    read: async () => computer.now,
    endSet: (done: boolean) => act(async () => ends.shift()?.(done)),
  };
  return computer;
}

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const slider = (name: string) =>
  screen.getByRole<HTMLInputElement>("slider", { name });
const drag = (name: string, percent: number) =>
  fireEvent.change(slider(name), { target: { value: String(percent) } });

test("the sliders follow a change made outside Heem", async () => {
  const computer = fakeComputer(speakers);
  render(<ComputerComfortRows api={computer} />);
  // Before the first answer they hold their place, off and without a reason.
  expect(slider("Volume").disabled).toBe(true);
  expect(screen.queryByText(/^Heem/)).toBeNull();
  await pass(0);
  expect(slider("Volume").value).toBe("60");
  computer.now = { ...speakers, volume_percent: 25 };
  await pass(READ_EVERY_MS);
  expect(slider("Volume").value).toBe("25");
  expect(slider("Brightness").value).toBe("40");
  expect(computer.setVolume).not.toHaveBeenCalled();
});

test("a fast drag sends one value at a time, and the last one", async () => {
  const computer = fakeComputer(speakers);
  render(<ComputerComfortRows api={computer} />);
  await pass(0);
  fireEvent.pointerDown(slider("Volume"));
  for (const percent of [50, 40, 30, 20]) drag("Volume", percent);
  expect(computer.setVolume.mock.calls).toEqual([["speakers", 50]]);
  // A reading from before the computer was done does not move the slider.
  await pass(KEEP_CHOSEN_MS + READ_EVERY_MS);
  expect(slider("Volume").value).toBe("20");
  await computer.endSet(true);
  expect(computer.setVolume.mock.calls).toEqual([
    ["speakers", 50],
    ["speakers", 20],
  ]);
});

test("a drag does not go on to an output that takes over", async () => {
  const computer = fakeComputer(speakers);
  render(<ComputerComfortRows api={computer} />);
  await pass(0);
  fireEvent.pointerDown(slider("Volume"));
  drag("Volume", 80);
  drag("Volume", 85);
  // The headset takes over before the first value is there, so it is refused.
  computer.now = { ...headset, volume_percent: 25 };
  await computer.endSet(false);
  await pass(0);
  expect(slider("Volume").value).toBe("25");
  // The rest of the same drag does nothing.
  drag("Volume", 90);
  expect(computer.setVolume.mock.calls).toEqual([["speakers", 80]]);
  expect(slider("Volume").value).toBe("25");
  // A new one is for the headset.
  fireEvent.pointerDown(slider("Volume"));
  drag("Volume", 30);
  expect(computer.setVolume).toHaveBeenLastCalledWith("headset", 30);
});

test("a screen that cannot be set has its slider off, with the reason", async () => {
  const computer = fakeComputer({
    ...speakers,
    brightness_percent: null,
    on_separate_monitor: true,
  });
  render(<ComputerComfortRows api={computer} />);
  await pass(0);
  expect(slider("Volume").disabled).toBe(false);
  expect(slider("Brightness").disabled).toBe(true);
  screen.getByText(
    "Heem cannot set this screen. Use the buttons on the screen.",
  );
  // A laptop's own screen has no buttons.
  computer.now = { ...speakers, brightness_percent: null };
  await pass(READ_EVERY_MS);
  screen.getByText("Heem cannot set the brightness of this screen.");
});

test("a computer Heem cannot set has no rows", async () => {
  render(<ComputerComfortRows api={fakeComputer(null)} />);
  await pass(0);
  expect(screen.queryByRole("slider")).toBeNull();
});
