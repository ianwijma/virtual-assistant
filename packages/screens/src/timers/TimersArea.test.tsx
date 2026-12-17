// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { bundledLayouts } from "../../layouts";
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
