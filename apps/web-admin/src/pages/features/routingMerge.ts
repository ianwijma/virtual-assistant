import type { Weekday } from "@heem/bridge";
import type { RoutingHow, RoutingRule, RoutingTarget } from "./features";
import {
  type ServerWindow,
  WEEK,
  type WeekWindow,
  windowsForServer,
} from "./weekSchedule";

// How the changes of a page go into what the server holds now, so that two
// admins who save at once keep each other's changes. A save compares three:
// what the page was made from (the base), the draft, and what is stored.

export type ServerTarget = { device: string } | { person: string };
export type ServerRule = {
  rule_id: string;
  owner: { type: "household" } | { type: "person"; person: string };
  what: "everything" | { source: { source_name: string } };
  when: "always" | { schedule: { windows: ServerWindow[] } };
  targets: ServerTarget[];
  arrival: "silent" | "sound" | "spoken";
};

const ARRIVAL_OF_HOW: Record<RoutingHow, ServerRule["arrival"]> = {
  silently: "silent",
  sound: "sound",
  spoken: "spoken",
};

const CHANGED_ELSEWHERE = "in another session. Discard your changes to see it.";

/** The end minute of a window, by its weekday and start: a row of the server's table. */
type WindowRows = Map<string, number>;

const rowKey = (day: Weekday, start: number) => `${day}@${start}`;

function rowsOf(windows: readonly ServerWindow[]): WindowRows {
  const rows: WindowRows = new Map();
  for (const { weekdays, start_minute, end_minute } of windows) {
    for (const day of weekdays) rows.set(rowKey(day, start_minute), end_minute);
  }
  return rows;
}

const pageRows = (windows: readonly WeekWindow[]) =>
  rowsOf(windowsForServer(windows));

/** Rows as windows, joined and ordered as the server does it. */
function windowsOfRows(rows: WindowRows): ServerWindow[] {
  const windows: ServerWindow[] = [];
  for (const { day } of WEEK) {
    const ofDay = [...rows]
      .filter(([key]) => key.startsWith(`${day}@`))
      .map(([key, end]) => ({ start: Number(key.split("@")[1]), end }))
      .sort((first, second) => first.start - second.start);
    for (const { start, end } of ofDay) {
      const joined = windows.find(
        (one) => one.start_minute === start && one.end_minute === end,
      );
      if (joined) joined.weekdays.push(day);
      else {
        windows.push({
          weekdays: [day],
          start_minute: start,
          end_minute: end,
        });
      }
    }
  }
  return windows;
}

/** Stored windows in the form a merge returns, to see whether it changed any. */
export const joinedWindows = (windows: readonly ServerWindow[]) =>
  windowsOfRows(rowsOf(windows));

/** What a stored rule says, as text: the same for two that do the same. */
function serverRuleContent(rule: ServerRule): string {
  return JSON.stringify([
    rule.what === "everything"
      ? null
      : rule.what.source.source_name.toLowerCase(),
    rule.when === "always"
      ? null
      : windowsOfRows(rowsOf(rule.when.schedule.windows)),
    rule.targets.map((one) =>
      "person" in one ? ["person", one.person] : ["device", one.device],
    ),
    rule.arrival,
  ]);
}

function serverTargetOf(target: RoutingTarget): ServerTarget {
  if (target.targetKind === "person") return { person: target.targetId };
  if (target.targetKind !== "removed") return { device: target.targetId };
  const id = target.targetId.slice(target.targetId.indexOf(":") + 1);
  return target.targetId.startsWith("person:")
    ? { person: id }
    : { device: id };
}

/** The page's rule as the server stores it. */
function serverRuleOf(rule: RoutingRule, ownerId: string): ServerRule {
  return {
    rule_id: rule.ruleKey,
    owner: { type: "person", person: ownerId },
    what:
      rule.what === "everything"
        ? "everything"
        : { source: { source_name: rule.what.sourceName } },
    when:
      rule.windows.length === 0
        ? "always"
        : {
            schedule: { windows: windowsOfRows(pageRows(rule.windows)) },
          },
    targets: rule.where.map(serverTargetOf),
    arrival: ARRIVAL_OF_HOW[rule.how],
  };
}

/**
 * The stored rules of a person with the page's changes in them. What another
 * session did to the other rules stays; a rule that both changed is refused.
 * `sent` is the draft of an earlier save whose answer never came: what of it
 * is stored was written by this page, so it is no change of someone else.
 */
export function mergedRules(
  base: readonly RoutingRule[],
  draft: readonly RoutingRule[],
  stored: readonly ServerRule[],
  sent: readonly RoutingRule[] | undefined,
  ownerId: string,
): ServerRule[] {
  const next = [...stored];
  const contentIn = (rules: readonly RoutingRule[], key: string) => {
    const rule = rules.find((one) => one.ruleKey === key);
    return rule && serverRuleContent(serverRuleOf(rule, ownerId));
  };
  const keys = new Set(
    [...base, ...draft, ...(sent ?? [])].map((one) => one.ruleKey),
  );
  for (const key of keys) {
    const at = next.findIndex((one) => one.rule_id === key);
    const held = next[at];
    const now = held && serverRuleContent(held);
    const isOurs = sent !== undefined && now === contentIn(sent, key);
    const was = isOurs ? now : contentIn(base, key);
    const wanted = contentIn(draft, key);
    if (was === wanted || now === wanted) continue;
    // The id of a new rule is this page's own: what is stored under it is too.
    if (was !== undefined && now !== was) {
      throw new Error(`A rule was changed ${CHANGED_ELSEWHERE}`);
    }
    const rule = draft.find((one) => one.ruleKey === key);
    if (rule === undefined) next.splice(at, 1);
    else if (at === -1) next.push(serverRuleOf(rule, ownerId));
    else next[at] = serverRuleOf(rule, ownerId);
  }
  return next;
}

/**
 * The stored quiet hours with the page's changes in them, in the same way. It
 * compares per weekday and start: the server joins windows with the same
 * hours, so a window that grew by a day is no change of its other days.
 */
export function mergedWindows(
  base: readonly WeekWindow[],
  draft: readonly WeekWindow[],
  stored: readonly ServerWindow[],
  sent: readonly WeekWindow[] | undefined,
): ServerWindow[] {
  const refuse = () => {
    throw new Error(`The quiet hours were changed ${CHANGED_ELSEWHERE}`);
  };
  const wasRows = pageRows(base);
  const wantedRows = pageRows(draft);
  const storedRows = rowsOf(stored);
  const sentRows = sent && pageRows(sent);
  const isOurs = (key: string) => {
    if (sent === undefined || sentRows === undefined) return false;
    if (storedRows.get(key) !== sentRows.get(key)) return false;
    if (storedRows.has(key)) return true;
    // Gone from both: the earlier save took it away only when what that save
    // put in its place is stored. Else someone else did.
    const before = base.find((one) => pageRows([one]).has(key));
    const moved = sent.find((one) => one.windowKey === before?.windowKey);
    return (
      moved === undefined ||
      [...pageRows([moved]).keys()].every(
        (one) => storedRows.get(one) === sentRows.get(one),
      )
    );
  };

  // A window changed here whose old hours are gone was changed by both.
  for (const window of draft) {
    const before = base.find((one) => one.windowKey === window.windowKey);
    if (!before) continue;
    const after = pageRows([window]);
    const isStored = [...after].every(
      ([key, end]) => storedRows.get(key) === end,
    );
    const isGone = [...pageRows([before])].some(
      ([key]) => !after.has(key) && !storedRows.has(key) && !isOurs(key),
    );
    if (isGone && !isStored) refuse();
  }

  const next = new Map(storedRows);
  const keys = new Set([
    ...wasRows.keys(),
    ...wantedRows.keys(),
    ...(sentRows?.keys() ?? []),
  ]);
  for (const key of keys) {
    const now = storedRows.get(key);
    const was = isOurs(key) ? now : wasRows.get(key);
    const wanted = wantedRows.get(key);
    if (was === wanted || now === wanted) continue;
    if (now !== was) refuse();
    if (wanted === undefined) next.delete(key);
    else next.set(key, wanted);
  }
  return windowsOfRows(next);
}
