import type { Notification } from "@heem/bridge";
import { expect, test } from "vitest";
import {
  applyNotificationMessage,
  needYouCount,
  settledDayLabel,
  sortIntoSections,
} from "./sections";

// Wednesday 9 December 2026, noon, local time.
const now = new Date(2026, 11, 9, 12, 0).getTime();
const hour = 60 * 60 * 1000;
const day = 24 * hour;

function make(id: string, overrides: Partial<Notification>): Notification {
  return {
    notification_id: id,
    owner: { type: "household" },
    kind: "notification",
    source_name: "assistant",
    title: id,
    body: "",
    arrived_at: now - hour,
    section: "needs_attention",
    needs_answer: false,
    seen_by: [],
    waiting_for_source: false,
    ...overrides,
  };
}

const ids = (list: Notification[]) =>
  list.map((entry) => entry.notification_id);

test("needs_answer comes first, then the newest", () => {
  const sections = sortIntoSections(
    [
      make("old", { arrived_at: now - 3 * hour }),
      make("new", { arrived_at: now - hour }),
      make("ask", { needs_answer: true, arrived_at: now - 5 * hour }),
    ],
    now,
    "ian",
  );
  expect(ids(sections.needsAttention)).toEqual(["ask", "new", "old"]);
});

test("an unseen notification stays on top until it is seen", () => {
  const sections = sortIntoSections(
    [
      make("seen-ask", { needs_answer: true, seen_by: ["ian"] }),
      make("unseen", { arrived_at: now - 5 * hour }),
    ],
    now,
    "ian",
  );
  expect(ids(sections.needsAttention)).toEqual(["unseen", "seen-ask"]);
});

test("a snoozed notification waits in Being worked on", () => {
  const sections = sortIntoSections(
    [
      make("asleep", { snoozed_until: now + hour }),
      make("awake", { snoozed_until: now - hour }),
    ],
    now,
    "ian",
  );
  expect(ids(sections.beingWorkedOn)).toEqual(["asleep"]);
  expect(ids(sections.needsAttention)).toEqual(["awake"]);
});

test("Settled is grouped by day, newest first", () => {
  const sections = sortIntoSections(
    [
      make("yesterday", { section: "settled", arrived_at: now - day }),
      make("today", { section: "settled", arrived_at: now - hour }),
    ],
    now,
    "ian",
  );
  expect(sections.settled.map((entry) => entry.dayLabel)).toEqual([
    "Today",
    "Yesterday",
  ]);
});

test("Settled shows one group per day, even with unseen items", () => {
  const sections = sortIntoSections(
    [
      make("a", {
        section: "settled",
        arrived_at: now - hour,
        seen_by: ["ian"],
      }),
      make("b", { section: "settled", arrived_at: now - day }),
      make("c", { section: "settled", arrived_at: now - 2 * hour }),
    ],
    now,
    "ian",
  );
  expect(sections.settled.map((entry) => entry.dayLabel)).toEqual([
    "Today",
    "Yesterday",
  ]);
});

test("day labels: Today, Yesterday, then the date", () => {
  expect(settledDayLabel(now - hour, now)).toBe("Today");
  expect(settledDayLabel(now - day, now)).toBe("Yesterday");
  expect(settledDayLabel(now - 12 * day, now)).toBe("Friday 27 November");
});

test("need you counts Needs attention", () => {
  expect(
    needYouCount(
      [
        make("a", {}),
        make("b", { section: "settled" }),
        make("c", { snoozed_until: now + hour }),
      ],
      now,
    ),
  ).toBe(1);
});

test("the messages add, replace and remove", () => {
  const first = make("a", { title: "one" });
  let list = applyNotificationMessage([], "notifications.delivered", {
    notification: first,
    delivery_id: "d1",
    arrival: "silent",
    owner_only: false,
  });
  expect(ids(list)).toEqual(["a"]);
  list = applyNotificationMessage(list, "notifications.changed", {
    notification: { ...first, title: "two" },
    delivery_id: "d2",
  });
  expect(list).toHaveLength(1);
  expect(list[0]?.title).toBe("two");
  list = applyNotificationMessage(list, "notifications.removed", {
    notification_id: "a",
    delivery_id: "d3",
  });
  expect(list).toEqual([]);
});
