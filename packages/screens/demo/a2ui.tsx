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

const line = (index: number, text: string, ticked = false) => ({
  item_id: `l${index}`,
  item_text: text,
  ticked,
  added_at: 0,
});

const sampleLists = [
  {
    list_id: "g",
    list_name: "Groceries",
    list_kind: "checklist",
    lines: [
      line(1, "Milk"),
      line(2, "Bread", true),
      line(3, "Eggs"),
      line(4, "Coffee", true),
    ],
  },
  {
    list_id: "p",
    list_name: "Packing for the trip",
    list_kind: "checklist",
    owner: "sam",
    lines: [line(5, "Passport"), line(6, "Charger", true)],
  },
  {
    list_id: "w",
    list_name: "Wi-Fi password",
    list_kind: "note",
    lines: [line(7, "On the fridge")],
  },
  {
    list_id: "x",
    list_name: "Everything",
    list_kind: "note",
    lines: Array.from({ length: 5000 }, (_, index) =>
      line(100 + index, `Item ${index + 1}`),
    ),
  },
].map((list) => ({
  shared_by_owner: false,
  may_change: true,
  shared_with: [],
  ...list,
}));

const checklistOpen = {
  lists: {
    checklists: [
      {
        title: "Groceries",
        summary: "2 left of 4",
        changed: "now",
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
      label: "Tea",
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
      repeat_days: ["monday", "tuesday", "wednesday", "thursday", "friday"],
      minute_of_day: 420,
      next_due_at: now + 3600000,
    },
    state: "running",
  },
  {
    timer: {
      timer_id: "a2",
      kind: "alarm",
      label: "Market",
      set_on: "d1",
      repeat_days: ["saturday"],
      minute_of_day: 540,
    },
    state: "done",
  },
  {
    timer: {
      timer_id: "r1",
      kind: "reminder",
      label: "Bins go out",
      set_on: "d1",
      repeat_days: [],
      next_due_at: now + 2 * 3600000,
    },
    state: "running",
  },
  {
    timer: {
      timer_id: "r2",
      kind: "reminder",
      label: "Call the dentist",
      set_on: "d1",
      repeat_days: [],
      next_due_at: now + 26 * 3600000,
    },
    state: "running",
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
      if (type === "device_copy.people_read") {
        return reply("device_copy.people", {
          people: [
            {
              person_id: "alex",
              name: "Alex",
              accent: "tide",
              has_photo: false,
            },
            {
              person_id: "sam",
              name: "Sam",
              accent: "ember",
              has_photo: false,
            },
            { person_id: "jo", name: "Jo", accent: "moss", has_photo: false },
          ],
        });
      }
      if (type === "device_copy.lists_read") {
        return reply("device_copy.lists", { lists: sampleLists });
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
            <div className="flex flex-col gap-3">
              <A2uiScreen
                dataModel={{}}
                layout={single({
                  component: "TimerCard",
                  label: "Pasta",
                  timeText: "04:32",
                  endsAtText: "18:40",
                  place: "Kitchen tablet",
                  state: "running",
                })}
              />
              <A2uiScreen
                dataModel={{}}
                layout={single({
                  component: "TimerCard",
                  label: "Pasta",
                  timeText: "04:32",
                  state: "running",
                  open: true,
                })}
              />
            </div>
          </Frame>
          <Frame id="alarm-card">
            <div className="flex flex-col gap-2">
              <A2uiScreen
                dataModel={{}}
                layout={single({
                  component: "AlarmCard",
                  label: "Wake up",
                  timeText: "07:00",
                  repeatText: "Every weekday",
                  state: "running",
                  enabled: true,
                })}
              />
              <A2uiScreen
                dataModel={{}}
                layout={single({
                  component: "AlarmCard",
                  label: "Market",
                  timeText: "09:00",
                  repeatText: "Saturday",
                  state: "running",
                  enabled: false,
                })}
              />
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
            </div>
          </Frame>
          <Frame id="checklist">
            <A2uiScreen
              dataModel={checklistOpen}
              layout={single({
                component: "Checklist",
                title: { "@path": "/lists/checklists/0/title" },
                changed: { "@path": "/lists/checklists/0/changed" },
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
            <BundledLayoutScreen screen="lists" bridge={bridge} />
          </Frame>
          <Frame id="list-checklist">
            <BundledLayoutScreen screen="list" listId="g" bridge={bridge} />
          </Frame>
          <Frame id="list-note">
            <BundledLayoutScreen screen="list" listId="w" bridge={bridge} />
          </Frame>
        </ReducedMotionProvider>
      </HeemIconProvider>
    </div>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Demo />);
