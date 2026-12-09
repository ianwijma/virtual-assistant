import type { ConversationSummary } from "./ChatScreen";

export type ConversationDay = {
  /** "Today", "Yesterday" or the date. */
  label: string;
  conversations: ConversationSummary[];
};

const dayMilliseconds = 24 * 60 * 60 * 1000;

function startOfDay(timestamp: number): number {
  const date = new Date(timestamp);
  return new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate(),
  ).getTime();
}

function dayLabel(timestamp: number, now: number): string {
  const days = Math.round(
    (startOfDay(now) - startOfDay(timestamp)) / dayMilliseconds,
  );
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  return new Date(timestamp).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
  });
}

/** Conversations grouped by the day of their last words, newest day first. */
export function groupConversationsByDay(
  conversations: ConversationSummary[],
  now: number,
): ConversationDay[] {
  const days: ConversationDay[] = [];
  const newestFirst = [...conversations].sort((a, b) => b.lastAt - a.lastAt);
  for (const conversation of newestFirst) {
    const label = dayLabel(conversation.lastAt, now);
    const day = days.find((entry) => entry.label === label);
    if (day) day.conversations.push(conversation);
    else days.push({ label, conversations: [conversation] });
  }
  return days;
}
