import type { GlanceBar } from "@heem/bridge";
import { describe, expect, it, vi } from "vitest";
import { glanceBarsToProps } from "./glanceBars";

const now = new Date(2026, 0, 10, 12, 0, 0);
const soon = now.getTime() + 134_000;

describe("glanceBarsToProps", () => {
  it("maps a ringing timer to a ringing bar that stops its timer", () => {
    const onStop = vi.fn();
    const bars: GlanceBar[] = [
      {
        bar_kind: "alarms",
        fact: { fact_kind: "timer", timer_id: "t1", ringing: true },
      },
    ];
    const [bar] = glanceBarsToProps(bars, now, onStop);
    expect(bar?.kind).toBe("ringing");
    expect(bar?.title).toBe("Timer");
    expect(bar?.time).toBeUndefined();
    bar?.onStop?.({} as never);
    expect(onStop).toHaveBeenCalledWith("t1");
  });

  it("shows the countdown of a running timer", () => {
    const [bar] = glanceBarsToProps(
      [
        {
          bar_kind: "alarms",
          fact: {
            fact_kind: "timer",
            timer_id: "t2",
            label: "Pasta",
            due_at: soon,
            ringing: false,
          },
        },
      ],
      now,
    );
    expect(bar).toMatchObject({ title: "Pasta", time: "02:14", kind: "plain" });
  });

  it("shows the time an alarm rings", () => {
    const [bar] = glanceBarsToProps(
      [
        {
          bar_kind: "alarms",
          fact: {
            fact_kind: "alarm",
            timer_id: "a1",
            due_at: new Date(2026, 0, 11, 7, 5).getTime(),
            ringing: false,
          },
        },
      ],
      now,
    );
    expect(bar).toMatchObject({ title: "Alarm", time: "07:05" });
  });

  it("shows the day of an alarm more than a day ahead", () => {
    const [bar] = glanceBarsToProps(
      [
        {
          bar_kind: "alarms",
          fact: {
            fact_kind: "alarm",
            timer_id: "a1",
            due_at: new Date(2026, 0, 30, 7, 5).getTime(),
            ringing: false,
          },
        },
      ],
      now,
    );
    expect(bar?.time).toMatch(/30.* 07:05$/);
  });

  it("makes a notification urgent, with its text", () => {
    const [bar] = glanceBarsToProps(
      [
        {
          bar_kind: "urgent_items",
          fact: {
            fact_kind: "notification",
            notification_id: "n1",
            title: "Door",
            body: "Open for an hour",
          },
        },
      ],
      now,
    );
    expect(bar).toMatchObject({
      title: "Door",
      description: "Open for an hour",
      kind: "urgent",
    });
  });

  it("shows a list with its open count", () => {
    const [bar] = glanceBarsToProps(
      [
        {
          bar_kind: "list",
          fact: {
            fact_kind: "list",
            list_id: "l1",
            list_name: "Shopping",
            open_entry_count: 4,
          },
        },
      ],
      now,
    );
    expect(bar).toMatchObject({
      title: "Shopping",
      description: "4 open",
      kind: "plain",
    });
  });
});
