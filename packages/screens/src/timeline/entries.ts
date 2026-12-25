import type { Icon } from "@heem/assets/icons";
import type { Notification } from "@heem/bridge";
import type { TimelineProps } from "@heem/ui";
import type { ReactNode } from "react";
import { approvalOutcome } from "../overview/ApprovalOutcome";
import { kindIcons } from "../overview/kinds";

// The ui package does not export the row types by name; they come from the props.
type TimelineRow = TimelineProps["rows"][number];

/** One thing on the timeline: it is coming (after now) or it happened. */
export type TimelineEntry = {
  entryId: string;
  /** When it is or was, in milliseconds. */
  at: number;
  title: string;
  text?: string;
  icon: Icon;
  /** A change kept on the device until home is back. */
  waiting?: boolean;
  /** How an approval was answered, such as "Approved". */
  approvalOutcome?: string;
};

const dayLength = 24 * 60 * 60 * 1000;

function startOfDay(timestamp: number): number {
  const date = new Date(timestamp);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

/** "Tomorrow", "Today", "Yesterday", or the date, such as "Friday 27 November". */
export function timelineDayLabel(at: number, now: number): string {
  const days = Math.round((startOfDay(at) - startOfDay(now)) / dayLength);
  if (days === 1) return "Tomorrow";
  if (days === 0) return "Today";
  if (days === -1) return "Yesterday";
  return new Date(at).toLocaleDateString("en-GB", {
    weekday: "long",
    day: "numeric",
    month: "long",
  });
}

/** The time at the left of a row, such as "19:30". */
export function timelineTime(at: number): string {
  return new Date(at).toLocaleTimeString("en-GB", {
    hour: "2-digit",
    minute: "2-digit",
  });
}

/**
 * The rows of the stream, newest first: what is coming above the Now mark
 * (the furthest on top), what happened below it. A day label sits where the
 * day changes; the Now mark is always on Today.
 */
export function buildTimelineRows(
  entries: TimelineEntry[],
  now: number,
  card: (entry: TimelineEntry) => ReactNode,
): TimelineRow[] {
  const sorted = [...entries].sort((first, second) => second.at - first.at);
  const coming = sorted.filter((entry) => entry.at > now);
  const happened = sorted.filter((entry) => entry.at <= now);
  const rows: TimelineRow[] = [];
  let currentDay: number | null = null;
  const enterDay = (at: number) => {
    const day = startOfDay(at);
    if (day === currentDay) return;
    currentDay = day;
    rows.push({
      type: "day",
      id: `day-${day}`,
      label: timelineDayLabel(at, now),
    });
  };
  for (const entry of coming) {
    enterDay(entry.at);
    rows.push({
      type: "item",
      id: entry.entryId,
      when: "coming",
      time: timelineTime(entry.at),
      card: card(entry),
    });
  }
  enterDay(now);
  rows.push({ type: "now", id: "now" });
  for (const entry of happened) {
    enterDay(entry.at);
    rows.push({
      type: "item",
      id: entry.entryId,
      when: "happened",
      time: timelineTime(entry.at),
      card: card(entry),
      waiting: entry.waiting,
    });
  }
  return rows;
}

/** Entries that happened, from the notifications that arrived. For the demo. */
export function timelineEntriesFromNotifications(
  notifications: Notification[],
): TimelineEntry[] {
  return notifications.map((notification) => ({
    entryId: notification.notification_id,
    at: notification.arrived_at,
    title: notification.title,
    text: notification.body,
    icon: kindIcons[notification.kind],
    approvalOutcome: approvalOutcome(notification),
  }));
}
