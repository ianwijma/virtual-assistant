import { describe, expect, it, vi } from "vitest";
import {
  applicationActions,
  applicationsBeforeTyping,
  applicationUseWeight,
  iconBatchSize,
  nextIconBatch,
  startApplicationAndNoteUse,
} from "./applications";
import { orderActions } from "./order";

const applications = [
  { desktop_file_id: "heem-proof.desktop", application_name: "Heem Proof App" },
  { desktop_file_id: "other.desktop", application_name: "Other Tool" },
];

const action = (name: string, title: string) => ({
  name,
  title,
  icon: (() => null) as never,
  keywords: [],
  run: () => {},
});

describe("applicationActions", () => {
  it("finds an application by name and starts it by its desktop file ID", () => {
    const launch = vi.fn();
    const found = orderActions(
      applicationActions(applications, launch),
      new Map(),
      "proof",
    );
    expect(found.map((action) => action.title)).toEqual(["Heem Proof App"]);
    found[0]?.run({} as never);
    expect(launch).toHaveBeenCalledWith("heem-proof.desktop");
  });

  it("carries the application's own icon when there is one", () => {
    const found = applicationActions(applications, vi.fn(), {
      "other.desktop": "data:image/png;base64,AAAA",
    });
    expect(found.map((entry) => entry.iconUrl)).toEqual([
      undefined,
      "data:image/png;base64,AAAA",
    ]);
  });
});

describe("starting an application", () => {
  it("notes the use only after the start worked", async () => {
    const used = vi.fn(async () => {});
    await startApplicationAndNoteUse(async () => {}, used, "a.desktop");
    expect(used).toHaveBeenCalledWith("application:a.desktop");

    const notUsed = vi.fn(async () => {});
    await expect(
      startApplicationAndNoteUse(
        async () => {
          throw new Error("could not start");
        },
        notUsed,
        "b.desktop",
      ),
    ).rejects.toThrow("could not start");
    expect(notUsed).not.toHaveBeenCalled();
  });
});

describe("nextIconBatch", () => {
  it("takes the next few rows not asked for, in order", () => {
    const wanted = Array.from({ length: 40 }, (_, n) => `app${n}.desktop`);
    const asked = new Set(["app0.desktop"]);
    const first = nextIconBatch(wanted, asked);
    expect(first).toHaveLength(iconBatchSize);
    expect(first[0]).toBe("app1.desktop");
    for (const id of first) asked.add(id);
    expect(nextIconBatch(wanted, asked)[0]).toBe(
      `app${iconBatchSize + 1}.desktop`,
    );
    for (const id of wanted) asked.add(id);
    expect(nextIconBatch(wanted, asked)).toEqual([]);
  });
});

describe("applicationsBeforeTyping", () => {
  const apps = applicationActions(applications, vi.fn());
  const actions = [action("open_a", "A"), action("open_b", "B")];

  it("lists no application on a first start", () => {
    const before = applicationsBeforeTyping(apps, new Map());
    expect(before.actions).toEqual([]);
  });

  it("lists an application once it was started, at three quarters of its use", () => {
    const scores = new Map([
      ["application:heem-proof.desktop", 8],
      ["open_a", 7],
      ["open_b", 5],
    ]);
    const before = applicationsBeforeTyping(apps, scores);
    expect(before.actions.map((entry) => entry.title)).toEqual([
      "Heem Proof App",
    ]);
    expect(applicationUseWeight).toBe(0.75);
    const ordered = orderActions(
      [...actions, ...before.actions],
      before.scores,
      "",
    );
    // 8 * 0.75 = 6: under the action with 7, over the one with 5.
    expect(ordered.map((entry) => entry.title)).toEqual([
      "A",
      "Heem Proof App",
      "B",
    ]);
  });

  it("puts the action first on a tie", () => {
    const scores = new Map([
      ["application:heem-proof.desktop", 8],
      ["open_a", 6],
    ]);
    const before = applicationsBeforeTyping(apps, scores);
    const ordered = orderActions(
      [...actions, ...before.actions],
      before.scores,
      "",
    );
    expect(ordered.map((entry) => entry.title)).toEqual([
      "A",
      "Heem Proof App",
      "B",
    ]);
  });

  it("leaves a search in its usual order", () => {
    const scores = new Map([["application:heem-proof.desktop", 8]]);
    const found = orderActions(apps, scores, "tool");
    expect(found.map((entry) => entry.title)).toEqual(["Other Tool"]);
  });
});
