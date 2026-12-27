// The timers area with a fake bridge that holds the board's sample timers, for
// screenshots. Open `timers.html`; `?scheme=dark` for the dark scheme,
// `?empty=1` for no timers, `?ring=1` for a ringing Pasta. The clock stands at
// 18:35:28 on the day of the board, so Pasta has 04:32 left. The fake bridge
// keeps the timers and applies every write.

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, Envelope, HouseholdTimer, Messages } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { useState } from "react";
import { createRoot } from "react-dom/client";
import { bundledLayouts, dateFromText } from "../layouts";
import { AppLayout, screenAreas, TimersArea, useWidthClass } from "../src";
import { answeringWrites } from "./answeringWrites";
import "./styles.css";

const params = new URLSearchParams(location.search);

const at = (day: number, hours: number, minutes: number, seconds = 0) =>
  new Date(2026, 11, 17 + day, hours, minutes, seconds).getTime();
const now = at(0, 18, 35, 28);

let counter = 100;

function sampleTimers(): HouseholdTimer[] {
  if (params.get("empty")) return [];
  const base = {
    set_on: "d1",
    repeat_days: [] as string[],
    created_at: now,
  };
  return [
    {
      timer: {
        ...base,
        timer_id: "pasta",
        kind: "timer",
        label: "Pasta",
        ring_on: "d2",
        duration_ms: 600_000,
        next_due_at: at(0, 18, 40),
      },
      state: params.get("ring") ? "ringing" : "running",
    },
    {
      timer: {
        ...base,
        timer_id: "tea",
        kind: "timer",
        label: "Tea",
        ring_on: "d3",
        duration_ms: 300_000,
      },
      state: "paused",
      remaining_ms: 180_000,
    },
    {
      timer: {
        ...base,
        timer_id: "wake",
        kind: "alarm",
        label: "Wake up",
        ring_on: "d1",
        minute_of_day: 7 * 60,
        repeat_days: ["monday", "tuesday", "wednesday", "thursday", "friday"],
        next_due_at: at(1, 7, 0),
      },
      state: "running",
    },
    {
      timer: {
        ...base,
        timer_id: "market",
        kind: "alarm",
        label: "Market",
        ring_on: "d1",
        minute_of_day: 9 * 60,
        repeat_days: ["saturday"],
      },
      state: "running",
    },
    {
      timer: {
        ...base,
        timer_id: "airport",
        kind: "alarm",
        label: "Airport",
        ring_on: "d1",
        minute_of_day: 5 * 60 + 30,
        due_date: "2027-01-15",
        next_due_at: new Date(2027, 0, 15, 5, 30).getTime(),
      },
      state: "running",
    },
    {
      timer: {
        ...base,
        timer_id: "bins",
        kind: "reminder",
        label: "Bins go out",
        minute_of_day: 20 * 60,
        next_due_at: at(0, 20, 0),
      },
      state: "running",
    },
    {
      timer: {
        ...base,
        timer_id: "dentist",
        kind: "reminder",
        label: "Call the dentist",
        minute_of_day: 9 * 60,
        next_due_at: at(1, 9, 0),
      },
      state: "running",
    },
  ].map((entry) => ({
    ...entry,
    // The Saturday alarm is off.
    switched_on: entry.timer.timer_id !== "market",
  })) as unknown as HouseholdTimer[];
}

/** A bridge that keeps the timers in memory and applies the writes it is sent. */
function fakeBridge(): Bridge {
  let timers = sampleTimers();
  const changed = new Set<(body: unknown, envelope: Envelope) => void>();
  const notify = () => {
    for (const listener of changed) listener({}, { type: "", id: 0, body: {} });
  };
  const reply = (type: string, body: unknown): Envelope => ({
    type,
    id: 1,
    body,
  });
  const edit = (timerId: string, change: (entry: HouseholdTimer) => void) => {
    timers = timers.map((entry) => {
      if (entry.timer.timer_id !== timerId) return entry;
      const next = { ...entry, timer: { ...entry.timer } };
      change(next);
      return next;
    });
    notify();
  };
  const sent: { type: string; body: unknown }[] = [];
  (window as unknown as { sent: typeof sent }).sent = sent;
  return {
    send: (type: string, body: Record<string, unknown>) => {
      sent.push({ type, body });
      const timerId = String(body.timer_id ?? "");
      switch (type) {
        case "device_copy.timer_set":
          timers = [
            ...timers,
            {
              timer: {
                timer_id: `n${++counter}`,
                kind: body.timer_kind,
                label: body.label,
                set_on: "d1",
                ring_on: body.ring_on ?? "d1",
                duration_ms: body.duration_ms,
                minute_of_day: body.minute_of_day,
                due_date: body.due_date,
                repeat_days: body.repeat_days,
                next_due_at:
                  typeof body.duration_ms === "number"
                    ? now + body.duration_ms
                    : (dateFromText(String(body.due_date))?.getTime() ??
                      at(1, 7, 0)),
              },
              state: "running",
              switched_on: true,
            } as unknown as HouseholdTimer,
          ];
          notify();
          break;
        case "device_copy.timer_pause":
          edit(timerId, (entry) => {
            entry.state = "paused";
            entry.remaining_ms = 272_000;
          });
          break;
        case "device_copy.timer_resume":
          edit(timerId, (entry) => {
            entry.state = "running";
          });
          break;
        case "device_copy.timer_extend":
          edit(timerId, (entry) => {
            entry.timer.next_due_at = (entry.timer.next_due_at ?? now) + 60_000;
          });
          break;
        case "device_copy.timer_cancel":
          timers = timers.filter((entry) => entry.timer.timer_id !== timerId);
          notify();
          break;
        case "device_copy.timer_stop":
          edit(timerId, (entry) => {
            entry.state = "done";
          });
          break;
        case "device_copy.timer_snooze":
          edit(timerId, (entry) => {
            entry.state = "running";
          });
          break;
        case "device_copy.timer_change":
          edit(timerId, (entry) => {
            if (typeof body.switched_on === "boolean") {
              entry.switched_on = body.switched_on;
            }
            if (typeof body.label === "string") entry.timer.label = body.label;
            if (typeof body.minute_of_day === "number") {
              entry.timer.minute_of_day = body.minute_of_day;
            }
            if (typeof body.due_date === "string") {
              entry.timer.due_date = body.due_date;
            }
          });
          break;
      }
      return 0;
    },
    request: async (type: keyof Messages, body: unknown) => {
      if (type === "device_copy.timers_read") {
        return reply("device_copy.timers", { timers });
      }
      if (type === "device_copy.identity_read") {
        return reply("device_copy.identity", { device_id: "d1" });
      }
      if (type === "clipboard.send_targets_read") {
        return reply("clipboard.send_targets", {
          send_targets: [
            { device_id: "d2", device_name: "Kitchen tablet" },
            { device_id: "d3", device_name: "Alex's phone" },
          ],
        });
      }
      if (type === "device_copy.layout_read") {
        const screen = (body as { screen: string }).screen;
        const layout = bundledLayouts[screen];
        return reply("device_copy.layout", {
          screen,
          layout_version: layout?.layout_version ?? 0,
          a2ui_layout: layout?.a2ui_layout ?? [],
        });
      }
      return reply("none", {});
    },
    subscribe: () => () => {},
    on: (
      type: string,
      listener: (body: unknown, envelope: Envelope) => void,
    ) => {
      if (type !== "device_copy.timers_changed") return () => {};
      changed.add(listener);
      return () => changed.delete(listener);
    },
    close: () => {},
  } as unknown as Bridge;
}

const bridge = answeringWrites(fakeBridge());
const person = { name: "Alex", initial: "A", accent: "tide" } as const;

function Demo() {
  const widthClass = useWidthClass();
  const [barKeys, setBarKeys] = useState([
    "overview",
    "assistant",
    "timeline",
    "chat",
  ]);
  return (
    <div
      className={`${params.get("scheme") === "dark" ? "dark" : "light"} accent-tide bg-bg text-text`}
    >
      <HeemIconProvider small>
        <ReducedMotionProvider reduced>
          <AppLayout
            areas={screenAreas}
            barKeys={barKeys}
            openKey="timers"
            onOpen={() => {}}
            onBarChange={setBarKeys}
            widthClass={widthClass}
            person={person}
          >
            <TimersArea bridge={bridge} now={now} widthClass={widthClass} />
          </AppLayout>
        </ReducedMotionProvider>
      </HeemIconProvider>
    </div>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Demo />);
