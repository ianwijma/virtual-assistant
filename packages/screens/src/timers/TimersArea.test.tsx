// @vitest-environment jsdom

import type { Bridge, Envelope, HouseholdTimer } from "@heem/bridge";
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
import { bundledLayouts, timersDataModel } from "../../layouts";
import { SAVE_WAIT_MS } from "../saving/useFormSave";
import { NewAlarmSheet } from "./NewAlarmSheet";
import { TimersArea } from "./TimersArea";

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
  // Nor a ResizeObserver, which an open list asks for.
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

const dueAt = 1_800_000_000_000;

const pasta = {
  timer: {
    timer_id: "t1",
    kind: "timer",
    label: "Pasta",
    set_on: "d1",
    ring_on: "d1",
    duration_ms: 600_000,
    repeat_days: [],
    // A repeat has already moved on: the occurrence that rang is another time.
    next_due_at: dueAt + 86_400_000,
  },
  state: "ringing",
  rang_due_at: dueAt,
};

const wakeUp = {
  timer: {
    timer_id: "a1",
    kind: "alarm",
    label: "Wake up",
    set_on: "d1",
    ring_on: "d1",
    minute_of_day: 420,
    repeat_days: [],
  },
  state: "done",
  switched_on: false,
};

function bridgeWith(timers: unknown[], sent: [string, unknown][]) {
  return {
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
      if (type === "device_copy.timers_read") {
        return { type: "device_copy.timers", id: 1, body: { timers } };
      }
      if (type === "device_copy.identity_read") {
        return {
          type: "device_copy.identity",
          id: 1,
          body: { device_id: "d1" },
        };
      }
      return {
        type: "clipboard.send_targets",
        id: 1,
        body: { send_targets: [] },
      };
    },
    on: () => () => {},
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;
}

test("the toggle of an alarm that is off sends switched_on", async () => {
  const sent: [string, unknown][] = [];
  render(
    <ReducedMotionProvider reduced>
      <TimersArea
        bridge={bridgeWith([wakeUp], sent)}
        now={dueAt}
        widthClass="narrow"
      />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Wake up")).toBeTruthy());
  screen.getByRole("switch").click();
  await waitFor(() =>
    expect(sent).toContainEqual([
      "device_copy.timer_change",
      { timer_id: "a1", switched_on: true },
    ]),
  );
});

const alarmSheet = (over: Partial<Parameters<typeof NewAlarmSheet>[0]>) => (
  <ReducedMotionProvider reduced>
    <NewAlarmSheet
      open
      onClose={() => {}}
      devices={[]}
      // Saturday 26 December 2026, 10:00.
      now={new Date(2026, 11, 26, 10).getTime()}
      onSave={async () => true}
      {...over}
    />
  </ReducedMotionProvider>
);

/** Lets the answer to a save come in: the sheet of a test stays open. */
const answered = () => act(async () => {});

test("a form closes only once it is saved, and is not locked without an answer", async () => {
  vi.useFakeTimers();
  try {
    const onClose = vi.fn();
    let answer = (_: boolean) => {};
    const onSave = vi.fn(
      () =>
        new Promise<boolean>((resolve) => {
          answer = resolve;
        }),
    );
    render(alarmSheet({ onSave, onClose }));
    const save = () =>
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
    save();
    // A second press while it waits is no second alarm.
    save();
    expect(onSave).toHaveBeenCalledTimes(1);
    await act(async () => answer(false));
    expect(screen.getByRole("alert").textContent).toContain("was not saved");
    save();
    await act(async () => vi.advanceTimersByTime(SAVE_WAIT_MS));
    expect(screen.getByRole("alert").textContent).toContain("No answer yet");
    expect(onClose).not.toHaveBeenCalled();
    // The first may still go through: another press makes no second alarm.
    expect(onSave).toHaveBeenCalledTimes(2);
    save();
    expect(onSave).toHaveBeenCalledTimes(2);
    // The answer comes late, and nothing was changed since.
    await act(async () => answer(true));
    expect(onClose).toHaveBeenCalledTimes(1);
  } finally {
    vi.useRealTimers();
  }
});

test("a new alarm is for tomorrow once its time has passed, and takes another date", async () => {
  const onSave = vi.fn(async () => true);
  render(alarmSheet({ onSave }));
  const save = () => screen.getByRole("button", { name: "Save" });
  fireEvent.click(save());
  await answered();
  expect(onSave).toHaveBeenLastCalledWith(
    expect.objectContaining({ minute_of_day: 420, due_date: "2026-12-27" }),
  );

  // Today at 07:00 is gone: it says so and does not save.
  const day = () => screen.getByLabelText("Day", { selector: "button" });
  fireEvent.click(day());
  fireEvent.click(screen.getByRole("option", { name: "Today" }));
  expect(screen.getByText(/This time has passed/)).toBeTruthy();
  expect((save() as HTMLButtonElement).disabled).toBe(true);

  // Another date needs its date first.
  fireEvent.click(day());
  // The first list may still be folding away.
  const others = screen.getAllByRole("option", { name: "Another date" });
  fireEvent.click(others[others.length - 1]);
  expect((save() as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(screen.getByLabelText("Date"), {
    target: { value: "2027-01-15" },
  });
  fireEvent.click(save());
  expect(onSave).toHaveBeenLastCalledWith(
    expect.objectContaining({ due_date: "2027-01-15", repeat_days: [] }),
  );
});

test("changing an alarm starts from its day, and a repeat without a day sends none", async () => {
  const onSave = vi.fn(async () => true);
  const start = {
    label: "Airport",
    minuteOfDay: 330,
    repeatDays: [],
    dueDate: "2027-01-15",
    ringOn: "",
  };
  const { unmount } = render(alarmSheet({ onSave, start, editing: true }));
  expect((screen.getByLabelText("Date") as HTMLInputElement).value).toBe(
    "2027-01-15",
  );
  // Nothing about the day or the time changed: no day is sent.
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(onSave).toHaveBeenLastCalledWith(
    expect.objectContaining({ due_date: undefined }),
  );
  await answered();
  fireEvent.change(screen.getByLabelText("Time"), {
    target: { value: "06:00" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(onSave).toHaveBeenLastCalledWith(
    expect.objectContaining({ due_date: "2027-01-15" }),
  );
  unmount();

  render(alarmSheet({ onSave }));
  fireEvent.click(screen.getByLabelText("Monday"));
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(onSave).toHaveBeenLastCalledWith(
    expect.objectContaining({ repeat_days: ["monday"], due_date: undefined }),
  );
});

test("an alarm shows the day it rings once, and none when it is over", () => {
  const now = new Date(2026, 11, 26, 10).getTime();
  const alarm = (over: object, state = "running") =>
    timersDataModel(
      [
        {
          timer: { ...wakeUp.timer, ...over },
          state,
          switched_on: true,
        } as unknown as HouseholdTimer,
      ],
      now,
    ).alarms[0].repeat_text;
  expect(alarm({ due_date: "2026-12-27" })).toBe("Tomorrow");
  expect(alarm({ due_date: "2027-01-15" })).toContain("15");
  expect(alarm({ due_date: "2028-02-29" })).toContain("2028");
  expect(alarm({ due_date: "2026-12-26" }, "done")).toBe("");
  expect(alarm({ repeat_days: ["monday"], due_date: "2026-12-01" })).toBe(
    "Monday",
  );
  expect(alarm({ repeat_days: ["monday"], due_date: "2027-01-15" })).toMatch(
    /^Monday · from /,
  );
});

test("Snooze on a ringing timer sends the timer's id and the occurrence's time", async () => {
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
      if (type === "device_copy.timers_read") {
        return { type: "device_copy.timers", id: 1, body: { timers: [pasta] } };
      }
      if (type === "device_copy.identity_read") {
        return {
          type: "device_copy.identity",
          id: 1,
          body: { device_id: "d1" },
        };
      }
      return {
        type: "clipboard.send_targets",
        id: 1,
        body: { send_targets: [] },
      };
    },
    on: () => () => {},
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;

  render(
    <ReducedMotionProvider reduced>
      <TimersArea bridge={bridge} now={dueAt} widthClass="narrow" />
    </ReducedMotionProvider>,
  );
  await waitFor(() => expect(screen.getByText("Pasta")).toBeTruthy());
  screen.getByRole("button", { name: "Snooze" }).click();
  await waitFor(() =>
    expect(sent).toContainEqual([
      "device_copy.timer_snooze",
      { timer_id: "t1", due_at: dueAt },
    ]),
  );
});
