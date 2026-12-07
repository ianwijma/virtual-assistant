import { describe, expect, it } from "vitest";
import {
  actionOfKey,
  filterGroups,
  firstReachableId,
  flatten,
  moveHighlight,
  type PanelEntry,
  searchKeepsKey,
  showsSearchLine,
} from "./action-panel";

const entry = (
  id: string,
  label: string,
  rest: Partial<PanelEntry> = {},
): PanelEntry => ({ id, label, ...rest });

const groups = [
  {
    actions: [
      entry("copy", "Copy", { keyHint: "↵" }),
      entry("save", "Save to a file…", { keyHint: "Ctrl S" }),
      entry("send", "Send to a device", {
        keyHint: "Ctrl T",
        disabled: true,
      }),
    ],
  },
  {
    actions: [
      entry("plain", "Copy as plain text", { keyHint: "Ctrl ⇧ C" }),
      entry("delete", "Delete", { keyHint: "Ctrl ⌫" }),
    ],
  },
];

describe("action panel", () => {
  it("shows the search line only above eight actions, never by touch", () => {
    const many = [
      { actions: Array.from({ length: 9 }, (_, n) => entry(`a${n}`, "A")) },
    ];
    const eight = [{ actions: many[0].actions.slice(0, 8) }];
    expect(showsSearchLine(many, false)).toBe(true);
    expect(showsSearchLine(eight, false)).toBe(false);
    expect(showsSearchLine(many, true)).toBe(false);
  });

  it("narrows to the matches and drops empty groups", () => {
    expect(filterGroups(groups, "to")).toEqual([
      { actions: [groups[0].actions[1], groups[0].actions[2]] },
    ]);
    expect(filterGroups(groups, "zz")).toEqual([]);
    expect(firstReachableId(flatten(filterGroups(groups, "to")))).toBe("save");
  });

  it("skips a dimmed action with the arrows", () => {
    const all = flatten(groups);
    expect(moveHighlight(all, "save", "ArrowDown")).toBe("plain");
    expect(moveHighlight(all, "plain", "ArrowUp")).toBe("save");
    expect(moveHighlight(all, "delete", "ArrowDown")).toBe("copy");
  });

  it("answers to a Ctrl key, but not for a dimmed action", () => {
    const all = flatten(groups);
    const press = (key: string, shiftKey = false) => ({
      key,
      ctrlKey: true,
      shiftKey,
    });
    expect(actionOfKey(all, press("s"))?.id).toBe("save");
    expect(actionOfKey(all, press("t"))).toBeUndefined();
    expect(actionOfKey(all, press("C", true))?.id).toBe("plain");
    expect(actionOfKey(all, press("Backspace"))?.id).toBe("delete");
  });

  it("lets the search line keep Ctrl+Backspace and Ctrl+A while it has text", () => {
    const ctrl = (key: string) => ({ key, ctrlKey: true, shiftKey: false });
    expect(searchKeepsKey(ctrl("Backspace"), "co")).toBe(true);
    expect(searchKeepsKey(ctrl("a"), "co")).toBe(true);
    expect(searchKeepsKey(ctrl("Backspace"), "")).toBe(false);
    expect(searchKeepsKey(ctrl("s"), "co")).toBe(false);
  });
});
