import type { Bridge } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import { createServerFeaturesInterface } from "./index";
import { CHANGE_LOST } from "./serverFeatures";
import { createDraftController, PartialSaveError } from "./useDraft";

/** A bridge that answers by message type and records every request. */
function fakeBridge(answers: Record<string, unknown>) {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      const reply = answers[type] as { type: string; body: unknown };
      return { id: 1, re: 1, ...reply };
    },
    on: () => () => {},
  } as unknown as Bridge;
  return { bridge, sent };
}

const PEOPLE = {
  type: "people.listed",
  body: {
    people: [{ person: "p1", email: "ian@home.example", role: "admin" }],
  },
};
const DEVICES = {
  type: "devices.listed",
  body: {
    devices: [
      { device: "d1", name: "Ian's phone", kind: "personal", person: "p1" },
      { device: "d2", name: "Kitchen tablet", kind: "household" },
    ],
  },
};

describe("the server features interface", () => {
  it("a save whose connection is lost ends as failed, and Discard goes on", async () => {
    const { bridge } = fakeBridge({
      "update.copy_removal.get": {
        type: "update.copy_removal",
        body: { removal_after_days: 30 },
      },
      "update.database_copies.list": {
        type: "update.database_copies",
        body: { copies: [] },
      },
    });
    const lost = new Set<() => void>();
    const answered = bridge.request;
    const features = createServerFeaturesInterface({
      ...bridge,
      request: (type, body) =>
        type === "update.copy_removal.set"
          ? new Promise(() => {})
          : answered(type, body),
      on: (type, listener) => {
        const tell = () => listener({} as never, {} as never);
        if (type === "session.connect_failed") lost.add(tell);
        return () => lost.delete(tell);
      },
    });
    const controller = createDraftController(
      features.loadBackups,
      features.saveBackups,
    );
    await controller.load();
    controller.setDraft({ copies: [], autoRemoveAfterDays: 7 });
    const saving = controller.save();
    const settled = controller.saveSettled();
    for (const tell of lost) tell();

    expect(await saving).toBe(false);
    await settled;
    expect(controller.getSnapshot()).toMatchObject({
      saving: false,
      problem: CHANGE_LOST,
      changeCount: 1,
    });
  });

  it("routing: shows the person's rules and saves a changed arrival", async () => {
    const rule = {
      rule_id: "r1",
      owner: { type: "person", person: "p1" },
      what: "everything",
      when: "always",
      targets: [{ device: "d2" }],
      arrival: "sound",
    };
    const { bridge, sent } = fakeBridge({
      "people.list": PEOPLE,
      "devices.list": DEVICES,
      "settings.read": {
        type: "settings.values",
        body: {
          owner: { type: "household" },
          values: [
            { setting_key: "notification_routing_rules", value: [rule] },
            {
              setting_key: "quiet_hours",
              value: {
                windows: [
                  { weekdays: [], start_minute: 1350, end_minute: 420 },
                ],
              },
            },
          ],
        },
      },
      "settings.write": { type: "settings.written", body: { denied: [] } },
    });
    const features = createServerFeaturesInterface(bridge);
    const routing = await features.loadRouting("ian@home.example");
    expect(routing.rules[0]).toMatchObject({
      ruleKey: "r1",
      what: "Everything",
      how: "sound",
      where: [
        { targetKind: "household-devices", targetName: "Kitchen tablet" },
      ],
    });
    expect(routing.quietFrom).toBe("22:30");
    expect(routing.quietTo).toBe("07:00");

    const draft = structuredClone(routing);
    if (draft.rules[0]) draft.rules[0].how = "spoken";
    await features.saveRouting("ian@home.example", draft);
    const write = sent.find((one) => one.type === "settings.write");
    expect(write?.body).toEqual({
      owner: { type: "household" },
      values: [
        {
          setting_key: "notification_routing_rules",
          value: [{ ...rule, arrival: "spoken" }],
        },
      ],
    });
  });

  it("routing: saving quiet hours keeps the windows the page did not edit", async () => {
    const weekend = {
      weekdays: ["saturday", "sunday"],
      start_minute: 60,
      end_minute: 600,
    };
    const weekdays = {
      weekdays: ["monday", "tuesday"],
      start_minute: 1350,
      end_minute: 420,
    };
    const { bridge, sent } = fakeBridge({
      "people.list": PEOPLE,
      "devices.list": DEVICES,
      "settings.read": {
        type: "settings.values",
        body: {
          owner: { type: "household" },
          values: [
            {
              setting_key: "quiet_hours",
              value: { windows: [weekdays, weekend] },
            },
          ],
        },
      },
      "settings.write": { type: "settings.written", body: { denied: [] } },
    });
    const features = createServerFeaturesInterface(bridge);
    const routing = await features.loadRouting("ian@home.example");
    await features.saveRouting("ian@home.example", {
      ...routing,
      quietFrom: "21:00",
    });
    const write = sent.find((one) => one.type === "settings.write");
    expect(write?.body).toEqual({
      owner: { type: "person", person: "p1" },
      values: [
        {
          setting_key: "quiet_hours",
          value: { windows: [{ ...weekdays, start_minute: 1260 }, weekend] },
        },
      ],
    });
  });

  it("routing: a denied key is an error line", async () => {
    const { bridge } = fakeBridge({
      "people.list": PEOPLE,
      "devices.list": DEVICES,
      "settings.read": {
        type: "settings.values",
        body: { owner: { type: "household" }, values: [] },
      },
      "settings.write": {
        type: "settings.written",
        body: { denied: ["quiet_hours"] },
      },
    });
    const features = createServerFeaturesInterface(bridge);
    const routing = await features.loadRouting("ian@home.example");
    await expect(
      features.saveRouting("ian@home.example", {
        ...routing,
        quietFrom: "21:00",
      }),
    ).rejects.toThrow("quiet_hours");
  });

  it("feedback: shows facts and logs, and removes a trimmed fact", async () => {
    const attached = (
      position: number,
      attachment_kind: "fact" | "log_line",
      attachment_text: string,
      label?: string,
    ) => ({
      position,
      attachment_kind,
      label,
      attachment_text,
      is_removed: false,
    });
    const { bridge, sent } = fakeBridge({
      "feedback.list": {
        type: "feedback.reports",
        body: {
          reports: [
            {
              report_key: "r1",
              kind: "bug_report",
              title: "Lights",
              filed_by_name: "Sam",
              filed_at: Date.UTC(2026, 11, 1),
              status: "waiting_for_review",
            },
          ],
        },
      },
      "feedback.preview": {
        type: "feedback.previewed",
        body: {
          repository: "a/b",
          title: "Lights",
          review_revision: 0,
          words: "The lights stay on.",
          report_attachments: [
            attached(0, "fact", "1.2.3", "App version"),
            attached(1, "fact", "82%", "Battery"),
            attached(2, "log_line", "first"),
          ],
        },
      },
      "feedback.remove_attachment": { type: "feedback.edited", body: {} },
    });
    const features = createServerFeaturesInterface(bridge);
    const loaded = await features.loadFeedback();
    expect(loaded.reports[0]).toMatchObject({
      sentOn: "2026-12-01",
      words: "The lights stay on.",
      attachedFacts: [
        { factKey: "fact-0", label: "App version", value: "1.2.3" },
        { factKey: "fact-1", label: "Battery", value: "82%" },
      ],
      logLines: [{ lineKey: "line-2", text: "first" }],
    });
    const draft = structuredClone(loaded);
    if (draft.reports[0]) {
      draft.reports[0].attachedFacts = draft.reports[0].attachedFacts.filter(
        (fact) => fact.label !== "App version",
      );
    }
    await features.saveFeedback(draft);
    expect(
      sent.find((one) => one.type === "feedback.remove_attachment")?.body,
    ).toEqual({ report_key: "r1", review_revision: 0, position: 0 });
  });

  it("feedback: a save sends the revision the page showed", async () => {
    const preview = (review_revision: number) => ({
      type: "feedback.previewed",
      body: {
        review_revision,
        words: "Words",
        report_attachments: [
          {
            position: 0,
            attachment_kind: "log_line",
            attachment_text: "line",
            is_removed: false,
          },
        ],
      },
    });
    const answers = {
      "feedback.list": {
        type: "feedback.reports",
        body: {
          reports: [{ report_key: "r1", filed_at: 0, status: "sending" }],
        },
      },
      "feedback.preview": preview(3),
      "feedback.remove_logs": {
        type: "admin.refused",
        body: { reason: "report_changed" },
      },
    };
    const { bridge, sent } = fakeBridge(answers);
    const features = createServerFeaturesInterface(bridge);
    const draft = await features.loadFeedback();
    // Another admin changes the report.
    answers["feedback.preview"] = preview(5);
    const trimmed = draft.reports.map((one) => ({ ...one, logLines: [] }));
    await expect(
      features.saveFeedback({ ...draft, reports: trimmed }),
    ).rejects.toThrow("Someone else changed this report");
    expect(
      sent.find((one) => one.type === "feedback.remove_logs")?.body,
    ).toEqual({ report_key: "r1", review_revision: 3 });
  });

  it("timers and lists: shows the server's, read-only, without private lists", async () => {
    const { bridge } = fakeBridge({
      "people.list": PEOPLE,
      "devices.list": DEVICES,
      "timers.household_read": {
        type: "timers.household",
        body: {
          timers: [
            {
              timer: {
                timer_id: "t1",
                kind: "alarm",
                label: "School",
                set_by: "p1",
                set_on: "d1",
                minute_of_day: 435,
                repeat_days: ["monday"],
              },
              state: "running",
            },
          ],
        },
      },
      "lists.household_read": {
        type: "lists.household",
        body: {
          lists: [
            {
              list_id: "l1",
              list_name: "Groceries",
              list_kind: "checklist",
              lines: [
                {
                  item_id: "i1",
                  item_text: "Bread",
                  ticked: true,
                  added_at: 1,
                },
              ],
            },
            {
              list_id: "l2",
              list_name: "Secret",
              list_kind: "note",
              owner: "p1",
              lines: [],
            },
          ],
        },
      },
    });
    const features = createServerFeaturesInterface(bridge);
    expect(features.canEdit).toEqual({ timers: false, lists: false });
    expect((await features.loadTimers()).timers[0]).toMatchObject({
      timerKey: "t1",
      kind: "alarm",
      setFor: "07:15 on Monday",
      personName: "ian",
      deviceName: "Ian's phone",
      enabled: true,
    });
    const { lists } = await features.loadLists();
    expect(lists.map((one) => one.name)).toEqual(["Groceries"]);
    expect(lists[0]?.entries[0]).toEqual({
      entryKey: "i1",
      text: "Bread",
      done: true,
    });
  });

  it("routing: a new rule uses the person's own device of that name, and an unedited rule added elsewhere stays", async () => {
    const other = {
      rule_id: "r9",
      owner: { type: "person", person: "p1" },
      what: "everything",
      when: "always",
      targets: [{ device: "d2" }],
      arrival: "sound",
    };
    const { bridge, sent } = fakeBridge({
      "people.list": PEOPLE,
      "devices.list": {
        type: "devices.listed",
        body: {
          devices: [
            { device: "dx", name: "Phone", kind: "personal", person: "p2" },
            { device: "d1", name: "Phone", kind: "personal", person: "p1" },
          ],
        },
      },
      "settings.read": {
        type: "settings.values",
        body: { owner: { type: "household" }, values: [] },
      },
      "settings.write": { type: "settings.written", body: { denied: [] } },
    });
    const features = createServerFeaturesInterface(bridge);
    const routing = await features.loadRouting("ian@home.example");
    // Another session adds a rule after this page loaded.
    const request = bridge.request.bind(bridge);
    bridge.request = (async (type: string, body: unknown) =>
      type === "settings.read" &&
      (body as { owner: { type: string } }).owner.type === "household"
        ? {
            id: 1,
            re: 1,
            type: "settings.values",
            body: {
              owner: { type: "household" },
              values: [
                { setting_key: "notification_routing_rules", value: [other] },
              ],
            },
          }
        : request(type as never, body as never)) as never;
    await features.saveRouting("ian@home.example", {
      ...routing,
      rules: [
        {
          ruleKey: "rule-1",
          what: "Everything",
          when: "Always",
          where: [{ targetKind: "own-devices", targetName: "Phone" }],
          how: "sound",
        },
      ],
    });
    const write = sent.find((one) => one.type === "settings.write");
    const body = write?.body as { values: { value: unknown[] }[] };
    const rules = body.values[0]?.value ?? [];
    expect(rules).toHaveLength(2);
    expect(rules[0]).toEqual(other);
    expect(rules[1]).toMatchObject({ targets: [{ device: "d1" }] });
  });

  it("routing: a rules write that stood and a quiet write that failed give a partial save", async () => {
    const { bridge } = fakeBridge({
      "people.list": PEOPLE,
      "devices.list": DEVICES,
      "settings.read": {
        type: "settings.values",
        body: { owner: { type: "household" }, values: [] },
      },
    });
    let writes = 0;
    const request = bridge.request.bind(bridge);
    bridge.request = (async (type: string, body: unknown) => {
      if (type !== "settings.write")
        return request(type as never, body as never);
      writes += 1;
      return {
        id: 1,
        re: 1,
        type: "settings.written",
        body: { denied: writes === 1 ? [] : ["quiet_hours"] },
      };
    }) as never;
    const features = createServerFeaturesInterface(bridge);
    const routing = await features.loadRouting("ian@home.example");
    const error = await features
      .saveRouting("ian@home.example", {
        ...routing,
        quietFrom: "21:00",
        rules: [
          {
            ruleKey: "rule-1",
            what: "Everything",
            when: "Always",
            where: [{ targetKind: "own-devices", targetName: "Ian's phone" }],
            how: "sound",
          },
        ],
      })
      .catch((caught: unknown) => caught);
    expect(error).toBeInstanceOf(PartialSaveError);
    // The stored rule has its permanent key, and only the quiet hours stay pending.
    const partial = error as PartialSaveError<{
      rules: { ruleKey: string }[];
      quietFrom: string;
    }>;
    expect(partial.stored.rules.map((rule) => rule.ruleKey)).toEqual([
      "p1:rule-1",
    ]);
    expect(partial.draft?.rules[0]?.ruleKey).toBe("p1:rule-1");
    expect(partial.draft?.quietFrom).toBe("21:00");
  });

  const COPY = {
    file_name: "heem-0.1.0-20261220T090000Z.db",
    made_at: new Date(2026, 11, 20, 9, 5).getTime(),
    version: "0.1.0",
    size_bytes: 40_000,
  };
  const BACKUP_ANSWERS = {
    "update.copy_removal.get": {
      type: "update.copy_removal",
      body: { removal_after_days: 90 },
    },
    "update.database_copies.list": {
      type: "update.database_copies",
      body: { copies: [COPY] },
    },
  };

  it("backups: shows the copies and saves the removal period", async () => {
    const { bridge, sent } = fakeBridge({
      ...BACKUP_ANSWERS,
      "update.copy_removal.set": {
        type: "update.copy_removal",
        body: { removal_after_days: null },
      },
    });
    const features = createServerFeaturesInterface(bridge);
    const backups = await features.loadBackups();
    expect(backups).toEqual({
      autoRemoveAfterDays: 90,
      copies: [
        {
          copyKey: COPY.file_name,
          madeOn: "2026-12-20 09:05",
          version: "0.1.0",
          sizeBytes: 40_000,
        },
      ],
    });
    await features.saveBackups({ ...backups, autoRemoveAfterDays: null });
    expect(
      sent.find((one) => one.type === "update.copy_removal.set")?.body,
    ).toEqual({ removal_after_days: null });
  });

  it("backups: removes a copy by its file name", async () => {
    const { bridge, sent } = fakeBridge({
      ...BACKUP_ANSWERS,
      "update.database_copies.remove": {
        type: "update.database_copies",
        body: { copies: [] },
      },
    });
    const features = createServerFeaturesInterface(bridge);
    await features.loadBackups();
    expect(await features.removeBackupCopy(COPY.file_name)).toEqual({
      autoRemoveAfterDays: 90,
      copies: [],
    });
    expect(sent.at(-1)).toEqual({
      type: "update.database_copies.remove",
      body: { file_name: COPY.file_name },
    });
  });

  it("backups: a refusal is a rejection with the server's reason", async () => {
    const refused = {
      type: "update.refused",
      body: { reason: "that database copy does not exist" },
    };
    const { bridge } = fakeBridge({
      "update.copy_removal.set": refused,
      "update.database_copies.remove": refused,
    });
    const features = createServerFeaturesInterface(bridge);
    const line = "The server refused this: that database copy does not exist.";
    await expect(
      features.saveBackups({ copies: [], autoRemoveAfterDays: 30 }),
    ).rejects.toThrow(line);
    await expect(features.removeBackupCopy("x")).rejects.toThrow(line);
  });

  it("routing: a revoked device of the same name is never the target", async () => {
    const { bridge, sent } = fakeBridge({
      "people.list": PEOPLE,
      "devices.list": {
        type: "devices.listed",
        body: {
          devices: [
            {
              device: "old",
              name: "Phone",
              kind: "personal",
              person: "p1",
              revoked: true,
            },
            {
              device: "new",
              name: "Phone",
              kind: "personal",
              person: "p1",
              revoked: false,
            },
          ],
        },
      },
      "settings.read": {
        type: "settings.values",
        body: { owner: { type: "household" }, values: [] },
      },
      "settings.write": { type: "settings.written", body: { denied: [] } },
    });
    const features = createServerFeaturesInterface(bridge);
    const routing = await features.loadRouting("ian@home.example");
    await features.saveRouting("ian@home.example", {
      ...routing,
      rules: [
        {
          ruleKey: "rule-1",
          what: "Everything",
          when: "Always",
          where: [{ targetKind: "own-devices", targetName: "Phone" }],
          how: "sound",
        },
      ],
    });
    expect(
      JSON.stringify(sent.find((one) => one.type === "settings.write")),
    ).toContain('"device":"new"');
  });
});
