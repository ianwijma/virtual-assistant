// Development only: the tablet's idle screen and speaker chip from fixed fake
// values, for screenshots. Open /src/tablet/preview/preview.html?state=day
// (day, dark, asleep, recognised or guest) on the client's dev server. With
// `&no-microphone` the idle screen of a computer whose microphone is gone.
import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, GlanceBar } from "@heem/bridge";
import { AssistantScreen, IdleScreen } from "@heem/screens";
import { ReducedMotionProvider } from "@heem/ui";
import { useEffect, useMemo } from "react";
import { createRoot } from "react-dom/client";
import "../../safe-area.css";
import "../../styles.css";
import { microphoneMissingWords } from "../../../../../packages/app-frame/src/settings/microphone";
import { TabletSpeakerChip } from "../../../../../packages/app-frame/src/tablet/TabletSpeakerChip";
import { useGlanceBars } from "../../../../../packages/app-frame/src/tablet/useGlanceBars";
import { useSpeakerChip } from "../../../../../packages/app-frame/src/tablet/useSpeakerChip";

const noon = new Date(2026, 11, 18, 12, 41, 0);
const night = new Date(2026, 11, 18, 23, 12, 0);

const fakeBars: GlanceBar[] = [
  {
    bar_kind: "alarms",
    fact: {
      fact_kind: "alarm",
      timer_id: "alarm-1",
      label: "Wake up",
      due_at: new Date(2026, 11, 19, 7, 0, 0).getTime(),
      ringing: false,
    },
  },
  {
    bar_kind: "alarms",
    fact: {
      fact_kind: "timer",
      timer_id: "timer-1",
      label: "Pasta",
      ringing: true,
    },
  },
  {
    bar_kind: "list",
    fact: {
      fact_kind: "list",
      list_id: "list-1",
      list_name: "Shopping",
      open_entry_count: 7,
    },
  },
];

/** A bridge that only lets the preview push messages to the page. */
function createPreviewBridge() {
  const listeners = new Map<string, Set<(body: unknown) => void>>();
  const bridge = {
    send: () => 0,
    request: () => new Promise(() => {}),
    subscribe: () => () => {},
    close: () => {},
    on: (type: string, listener: (body: unknown) => void) => {
      const set = listeners.get(type) ?? new Set();
      set.add(listener);
      listeners.set(type, set);
      return () => set.delete(listener);
    },
  } as unknown as Bridge;
  const push = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  return { bridge, push };
}

const figureStandIn = (
  <div
    className="rounded-full bg-accent-soft"
    style={{ height: "min(40dvh, 320px)", aspectRatio: "1" }}
  />
);

function IdlePreview({ state }: { state: "day" | "dark" | "asleep" }) {
  const { bridge, push } = useMemo(createPreviewBridge, []);
  const now = state === "day" ? noon : night;
  const bars = useGlanceBars(bridge, now);
  useEffect(() => push("glance.bars", { bars: fakeBars }), [push]);
  return (
    <IdleScreen
      now={now}
      bars={bars}
      figure={() => figureStandIn}
      assistants={[{ name: "Ada" }, { name: "Bo" }]}
      darkness={state === "day" ? "day" : state === "dark" ? "dark" : "night"}
      night={state !== "day"}
      nightScreen={state === "asleep" ? "figure_asleep" : "clock"}
      onTouch={() => {}}
      fault={
        new URLSearchParams(location.search).has("no-microphone")
          ? microphoneMissingWords
          : undefined
      }
    />
  );
}

function ChipPreview({ state }: { state: "recognised" | "guest" }) {
  const { bridge, push } = useMemo(createPreviewBridge, []);
  const { chip, reportWrongMatch } = useSpeakerChip(bridge);
  useEffect(() => {
    if (state === "guest") push("speaker.guest", {});
    else
      push("speaker.recognised", {
        chip: 1,
        person: "person-1",
        name: "Alex",
        has_photo: false,
        accent: "ember",
      });
  }, [push, state]);
  return (
    <div className="fixed inset-[0px] bg-bg">
      <AssistantScreen
        assistantName="Ada"
        figure={figureStandIn}
        widthClass="wide"
        onStartCall={() => {}}
        chatShown={false}
        onToggleChat={() => {}}
        entries={[]}
        onSend={() => {}}
        speakerChip={
          chip ? (
            <TabletSpeakerChip chip={chip} onWrongMatch={reportWrongMatch} />
          ) : undefined
        }
      />
    </div>
  );
}

function Preview() {
  const state = new URLSearchParams(location.search).get("state") ?? "day";
  if (state === "recognised" || state === "guest")
    return <ChipPreview state={state} />;
  if (state === "dark" || state === "asleep")
    return <IdlePreview state={state} />;
  return <IdlePreview state="day" />;
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <ReducedMotionProvider reduced={false}>
      <HeemIconProvider>
        <div className="min-h-screen bg-bg text-text">
          <Preview />
        </div>
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}
