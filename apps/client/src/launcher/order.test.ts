import { describe, expect, it } from "vitest";
import { orderActions } from "./order";

const actions = [
  { name: "open_notifications", title: "Notifications", keywords: ["alerts"] },
  { name: "open_timers", title: "Timers", keywords: ["alarms"] },
  { name: "open_settings", title: "Settings", keywords: ["preferences"] },
  { name: "open_area_chat", title: "Chat", keywords: ["open"] },
];
const names = (list: { name: string }[]) => list.map((entry) => entry.name);

describe("orderActions", () => {
  it("orders by use, most used first", () => {
    const scores = new Map([
      ["open_settings", 9],
      ["open_timers", 3],
    ]);
    expect(names(orderActions(actions, scores, ""))).toEqual([
      "open_settings",
      "open_timers",
      "open_notifications",
      "open_area_chat",
    ]);
  });

  it("keeps the registry order for equal use", () => {
    expect(names(orderActions(actions, new Map(), ""))).toEqual(names(actions));
  });

  it("keeps only the matches, word starts first", () => {
    const scores = new Map([["open_notifications", 5]]);
    // "t" starts the word "Timers"; the others only hold it inside.
    expect(names(orderActions(actions, scores, "t"))).toEqual([
      "open_timers",
      "open_notifications",
      "open_settings",
      "open_area_chat",
    ]);
  });

  it("finds an action by its keyword, ignoring case", () => {
    expect(names(orderActions(actions, new Map(), "PREF"))).toEqual([
      "open_settings",
    ]);
  });

  it("leaves nothing when nothing matches", () => {
    expect(orderActions(actions, new Map(), "zxq")).toEqual([]);
  });
});
