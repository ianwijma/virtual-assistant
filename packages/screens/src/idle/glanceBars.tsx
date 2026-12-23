import { Alarm, Bell, ListChecks, Timer } from "@heem/assets/icons";
import type { GlanceBar } from "@heem/bridge";
import { type GlanceBarKind, type GlanceBarProps, Icon } from "@heem/ui";
import { callTimeLabel } from "../call/callTime";

const pad = (value: number): string => String(value).padStart(2, "0");

function clockTime(at: number): string {
  const date = new Date(at);
  return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function barKind(bar: GlanceBar, ringing: boolean): GlanceBarKind {
  if (ringing) return "ringing";
  return bar.bar_kind === "urgent_items" ? "urgent" : "plain";
}

/**
 * Maps the bars the server sent to the props of the shelf's glance bars.
 * A timer shows its countdown, an alarm the time it rings; a ringing bar
 * has its Stop button, which calls `onStopTimer` with the timer.
 */
export function glanceBarsToProps(
  bars: GlanceBar[],
  now: Date,
  onStopTimer?: (timerId: string) => void,
): GlanceBarProps[] {
  return bars.map((bar) => glanceBarToProps(bar, now, onStopTimer));
}

function glanceBarToProps(
  bar: GlanceBar,
  now: Date,
  onStopTimer?: (timerId: string) => void,
): GlanceBarProps {
  const { fact } = bar;
  switch (fact.fact_kind) {
    case "alarm":
      return {
        icon: <Icon icon={Alarm} />,
        title: fact.label ?? "Alarm",
        time: clockTime(fact.due_at),
        kind: barKind(bar, fact.ringing),
        onStop: () => onStopTimer?.(fact.timer_id),
      };
    case "timer":
      return {
        icon: <Icon icon={Timer} />,
        title: fact.label ?? "Timer",
        time:
          fact.due_at === undefined || fact.ringing
            ? undefined
            : callTimeLabel(fact.due_at - now.getTime()),
        kind: barKind(bar, fact.ringing),
        onStop: () => onStopTimer?.(fact.timer_id),
      };
    case "notification":
      return {
        icon: <Icon icon={Bell} />,
        title: fact.title,
        description: fact.body,
        kind: "urgent",
      };
    case "list":
      return {
        icon: <Icon icon={ListChecks} />,
        title: fact.list_name,
        description: `${fact.open_entry_count} open`,
        kind: "plain",
      };
  }
}
