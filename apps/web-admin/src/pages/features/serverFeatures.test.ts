import type { Bridge } from "@heem/bridge";
import { describe, expect, it } from "vitest";
import { createServerFeaturesInterface } from "./index";

/** A bridge that answers by message type and records every request. */
function fakeBridge(answers: Record<string, unknown>) {
  const sent: { type: string; body: unknown }[] = [];
  const bridge = {
    request: async (type: string, body: unknown) => {
      sent.push({ type, body });
      const reply = answers[type] as { type: string; body: unknown };
      return { id: 1, re: 1, ...reply };
    },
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
    const body =
      "Bug | Tablet | From Sam\n\nThe lights stay on.\n\n" +
      "## Attached automatically\n\n- App version: 1.2.3\n- Battery: 82%\n\n" +
      "## Recent logs (1 lines)\n\n```\nfirst\n```\n";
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
        body: { repository: "a/b", title: "Lights", body, review_revision: 0 },
      },
      "feedback.remove_attachment": { type: "feedback.edited", body: {} },
    });
    const features = createServerFeaturesInterface(bridge);
    const loaded = await features.loadFeedback();
    expect(loaded.reports[0]).toMatchObject({
      sentOn: "2026-12-01",
      words: "The lights stay on.",
      appVersion: "1.2.3",
      attachedFacts: [{ factKey: "fact-1", label: "Battery", value: "82%" }],
      logLines: [{ lineKey: "line-2", text: "first" }],
    });
    const draft = structuredClone(loaded);
    if (draft.reports[0]) draft.reports[0].attachedFacts = [];
    await features.saveFeedback(draft);
    expect(
      sent.find((one) => one.type === "feedback.remove_attachment")?.body,
    ).toEqual({ report_key: "r1", position: 1 });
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
});
