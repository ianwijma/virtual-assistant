// A page that shows the A2UI cards and the two bundled screens with sample
// data, for screenshots. Open `a2ui.html`; `?scheme=dark` for the dark scheme.

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, Envelope, Messages } from "@heem/bridge";
import { A2uiScreen, ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import { BundledLayoutScreen, bundledLayouts } from "../layouts";
import "./styles.css";

const heem = "heem.local:catalog/1";

/** A layout of one component, with literal values. */
function single(component: Record<string, unknown>) {
  return [
    { version: "1.0", createSurface: { surfaceId: "one", catalogId: heem } },
    {
      version: "1.0",
      updateComponents: {
        surfaceId: "one",
        components: [{ id: "root", ...component }],
      },
    },
  ];
}

const stop = {
  event: { name: "timer.stop", context: { timer_id: "t1" } },
};
const snooze = {
  event: { name: "timer.snooze", context: { timer_id: "t1" } },
};

const longRows = Array.from({ length: 5000 }, (_, index) => ({
  title: `Item ${index + 1}`,
  description: index % 3 === 0 ? "Added by Sam" : undefined,
}));

const listsData = {
  lists: {
    checklists: [
      {
        title: "Groceries",
        summary: "3 left of 8",
        is_private: false,
        open: false,
        items: [],
      },
      {
        title: "Packing for the trip",
        summary: "2 left of 4",
        is_private: true,
        open: false,
        items: [],
      },
    ],
    notes: [
      {
        title: "Wi-Fi password",
        text: "On the fridge",
        changed: "Sam, 2 h ago",
      },
    ],
    long_rows: longRows,
  },
};

const checklistOpen = {
  lists: {
    checklists: [
      {
        title: "Groceries",
        summary: "2 left of 4",
        is_private: false,
        open: true,
        items: [
          { text: "Milk", done: false },
          { text: "Bread", done: true },
          { text: "Eggs", done: false },
          { text: "Coffee", done: true },
        ],
      },
    ],
  },
};

const now = Date.now();
const sampleTimers = [
  {
    timer: {
      timer_id: "t1",
      kind: "timer",
      label: "Pasta",
      set_on: "d1",
      repeat_days: [],
      duration_ms: 600000,
      started_at: now - 100000,
      next_due_at: now + 272000,
    },
    state: "running",
  },
  {
    timer: {
      timer_id: "t2",
      kind: "timer",
      label: "Laundry",
      set_on: "d1",
      repeat_days: [],
      duration_ms: 3600000,
    },
    state: "paused",
    remaining_ms: 1500000,
  },
  {
    timer: {
      timer_id: "a1",
      kind: "alarm",
      label: "Wake up",
      set_on: "d1",
      repeat_days: [],
      minute_of_day: 450,
      next_due_at: now + 3600000,
    },
    state: "ringing",
  },
  {
    timer: {
      timer_id: "a2",
      kind: "alarm",
      label: "Weekend",
      set_on: "d1",
      repeat_days: [],
      minute_of_day: 540,
    },
    state: "done",
  },
];

/** A bridge that answers the layout and timers reads. */
function fakeBridge(): Bridge {
  const reply = (type: string, body: unknown): Envelope => ({
    type,
    id: 1,
    body,
  });
  return {
    send: () => 0,
    request: async (type: keyof Messages, body: unknown) => {
      if (type === "device_copy.timers_read") {
        return reply("device_copy.timers", { timers: sampleTimers });
      }
      const screen = (body as { screen: string }).screen;
      const layout = bundledLayouts[screen];
      return reply("device_copy.layout", {
        screen,
        layout_version: layout?.layout_version ?? 0,
        a2ui_layout: layout?.a2ui_layout ?? [],
      });
    },
    subscribe: () => () => {},
    on: () => () => {},
    close: () => {},
  } as Bridge;
}

const bridge = fakeBridge();
const params = new URLSearchParams(location.search);

function Frame({ id, children }: { id: string; children: React.ReactNode }) {
  return (
    <div id={id} className="w-[420px] p-4">
      {children}
    </div>
  );
}

function Demo() {
  return (
    <div
      className={`${params.get("scheme") === "dark" ? "dark" : "light"} accent-tide min-h-dvh bg-bg text-text`}
    >
      <HeemIconProvider small>
        <ReducedMotionProvider reduced>
          <Frame id="timer-card">
            <A2uiScreen
              dataModel={{}}
              layout={single({
                component: "TimerCard",
                label: "Pasta",
                timeText: "04:32",
                place: "Kitchen tablet",
                state: "running",
              })}
            />
          </Frame>
          <Frame id="alarm-card">
            <A2uiScreen
              dataModel={{}}
              layout={single({
                component: "AlarmCard",
                label: "Wake up",
                timeText: "07:30",
                place: "Bedroom",
                state: "ringing",
                enabled: true,
                onStop: stop,
                onSnooze: snooze,
              })}
            />
          </Frame>
          <Frame id="checklist">
            <A2uiScreen
              dataModel={checklistOpen}
              layout={single({
                component: "Checklist",
                title: { "@path": "/lists/checklists/0/title" },
                summary: { "@path": "/lists/checklists/0/summary" },
                open: true,
                items: { "@path": "/lists/checklists/0/items" },
              })}
            />
          </Frame>
          <Frame id="note">
            <A2uiScreen
              dataModel={{}}
              layout={single({
                component: "Note",
                title: "Wi-Fi password",
                text: "On the fridge",
                changed: "Sam, 2 h ago",
              })}
            />
          </Frame>
          <Frame id="timers-screen">
            <BundledLayoutScreen screen="timers" bridge={bridge} />
          </Frame>
          <Frame id="lists-screen">
            <BundledLayoutScreen
              screen="lists"
              bridge={bridge}
              listsData={listsData}
            />
          </Frame>
        </ReducedMotionProvider>
      </HeemIconProvider>
    </div>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Demo />);
