import { describe, expect, it } from "vitest";
import {
  closedSelector,
  listSlots,
  rowControls,
  rowKeyTarget,
  type SelectorCallbacks,
  type SelectorEntry,
  type SelectorEntryKey,
  type SelectorProvider,
  searchEntries,
  selectorStep,
} from "./selector";

const amy = { providerId: "piper", entryId: "amy" };
const open = { ...closedSelector, open: true };

function recorder() {
  const calls: string[] = [];
  const callbacks: SelectorCallbacks = {
    onChoose: (entry: SelectorEntryKey) =>
      calls.push(`choose ${entry.entryId}`),
    onPreviewStart: (entry) => calls.push(`preview ${entry.entryId}`),
    onPreviewStop: (entry) => calls.push(`stop ${entry.entryId}`),
  };
  return { calls, callbacks };
}

const providers: SelectorProvider[] = [
  {
    id: "piper",
    name: "Piper",
    mark: null,
    entryList: {
      state: "loaded",
      entries: [
        { id: "amy", name: "Amy", description: "English (US)" },
        { id: "pim", name: "Pim", description: "Nederlands (NL)" },
      ],
    },
  },
  { id: "kokoro", name: "Kokoro", mark: null, entryList: { state: "loading" } },
  {
    id: "eleven",
    name: "ElevenLabs",
    mark: null,
    entryList: {
      state: "loaded",
      entries: [{ id: "amelia", name: "Amelia", description: "English (UK)" }],
    },
  },
  {
    id: "blocked",
    name: "Blocked",
    mark: null,
    blocked: { reason: "Needs a key" },
    entryList: {
      state: "loaded",
      entries: [{ id: "ama", name: "Ama" }],
    },
  },
];

describe("selectorStep", () => {
  it("closes and reports the entry when one is chosen", () => {
    const { calls, callbacks } = recorder();
    const next = selectorStep(open, { kind: "choose", entry: amy }, callbacks);
    expect(next.open).toBe(false);
    expect(calls).toEqual(["choose amy"]);
  });

  it("plays a preview without choosing and stays open", () => {
    const { calls, callbacks } = recorder();
    let state = selectorStep(
      open,
      { kind: "preview-start", entry: amy },
      callbacks,
    );
    state = selectorStep(
      state,
      { kind: "preview-stop", entry: amy },
      callbacks,
    );
    expect(state.open).toBe(true);
    expect(calls).toEqual(["preview amy", "stop amy"]);
  });
});

describe("searchEntries", () => {
  it("finds entries across providers, grouped, and skips blocked ones", () => {
    const groups = searchEntries(providers, "am");
    expect(
      groups.map((group) => [
        group.provider.id,
        group.entries.map((entry) => entry.id),
      ]),
    ).toEqual([
      ["piper", ["amy"]],
      ["eleven", ["amelia"]],
    ]);
  });

  it("searches the second line too", () => {
    expect(searchEntries(providers, "nederlands")[0]?.entries[0]?.id).toBe(
      "pim",
    );
  });
});

describe("rowKeyTarget", () => {
  it("moves through the rows with the arrows, Home and End", () => {
    expect(rowKeyTarget(3, -1, "ArrowDown")).toBe(0);
    expect(rowKeyTarget(3, 0, "ArrowDown")).toBe(1);
    expect(rowKeyTarget(3, 0, "ArrowUp")).toBe(2);
    expect(rowKeyTarget(3, 1, "End")).toBe(2);
    expect(rowKeyTarget(3, 2, "Home")).toBe(0);
    // Enter is the row's own button: it is left to the browser.
    expect(rowKeyTarget(3, 1, "Enter")).toBeNull();
  });

  it("chooses the row it moved to with Enter", () => {
    const { calls, callbacks } = recorder();
    const rows = [amy, { providerId: "piper", entryId: "pim" }];
    const to = rowKeyTarget(rows.length, 0, "ArrowDown") ?? 0;
    const next = selectorStep(
      open,
      { kind: "choose", entry: rows[to] as SelectorEntryKey },
      callbacks,
    );
    expect(next.open).toBe(false);
    expect(calls).toEqual(["choose pim"]);
  });
});

describe("rowControls", () => {
  const plain: SelectorEntry = { id: "amy", name: "Amy" };
  const downloading: SelectorEntry = {
    id: "nat",
    name: "Nathalie",
    download: { state: "downloading", percent: 42 },
  };

  it("draws no control whose callback is missing", () => {
    const controls = rowControls(plain, false, { onChoose: () => {} });
    expect(controls).toEqual({ download: null, play: null, star: false });
    expect(listSlots([controls])).toEqual({
      download: false,
      play: false,
      star: false,
    });
  });

  it("keeps a slot that another row uses", () => {
    const callbacks = { onChoose: () => {}, onDownloadCancel: () => {} };
    const rows = [
      rowControls(plain, false, callbacks),
      rowControls(downloading, false, callbacks),
    ];
    expect(rows[0]?.play).toBeNull();
    expect(rows[1]).toEqual({
      download: "percent",
      play: "cancel",
      star: false,
    });
    expect(listSlots(rows)).toEqual({
      download: true,
      play: true,
      star: false,
    });
  });

  it("shows stop while a preview plays", () => {
    const callbacks = {
      onChoose: () => {},
      onPreviewStart: () => {},
      onPreviewStop: () => {},
    };
    expect(rowControls(plain, true, callbacks).play).toBe("stop");
    expect(rowControls(plain, false, callbacks).play).toBe("play");
  });
});
