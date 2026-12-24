import type { Bridge } from "@heem/bridge";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { WallpaperGalleries } from "./features";
import { createServerFeaturesInterface } from "./index";
import { CHANGE_LOST } from "./serverFeatures";
import {
  countChanges,
  createDraftController,
  PartialSaveError,
} from "./useDraft";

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

  it("clipboard: reads and writes the limit, and a refusal rejects", async () => {
    const retention = {
      type: "clipboard.retention",
      body: {
        history_limit: "one_year",
        kept_item_count: 3,
        kept_text_bytes: 42,
      },
    };
    const { bridge, sent } = fakeBridge({
      "clipboard.retention_read": retention,
      "clipboard.retention_write": retention,
    });
    const features = createServerFeaturesInterface(bridge);
    const loaded = await features.loadClipboard();
    expect(loaded).toEqual({
      historyLimit: "one_year",
      keptItemCount: 3,
      keptTextBytes: 42,
    });
    await features.saveClipboard({ ...loaded, historyLimit: "one_month" });
    expect(sent).toEqual([
      { type: "clipboard.retention_read", body: {} },
      {
        type: "clipboard.retention_write",
        body: { history_limit: "one_month" },
      },
    ]);

    const refusing = fakeBridge({
      "clipboard.retention_write": {
        type: "admin.refused",
        body: { reason: "service_failed", detail: "it failed" },
      },
    });
    await expect(
      createServerFeaturesInterface(refusing.bridge).saveClipboard(loaded),
    ).rejects.toThrow();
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

/** A server that holds galleries and answers the wallpaper calls. */
function wallpaperServer() {
  const galleries: {
    gallery_id: string;
    gallery_name: string;
    change_every_minutes: number;
    members_may_add: boolean;
    pictures: { picture_id: string; picture_path: string }[];
    assigned_device_ids: string[];
    assigned_to_all_household_devices: boolean;
  }[] = [];
  const sent: { type: string; body: Record<string, unknown> }[] = [];
  const uploads: string[] = [];
  /** Uploads of a file of this name are refused. */
  const refused = new Set<string>();
  let made = 0;

  const answer = (type: string, body: Record<string, unknown>) => {
    switch (type) {
      case "wallpapers.galleries_read":
        return {
          type: "wallpapers.galleries",
          body: {
            galleries: structuredClone(galleries),
            household_devices: [
              { device_id: "d1", device_name: "Kitchen tablet" },
              { device_id: "d2", device_name: "Hall tablet" },
            ],
          },
        };
      case "wallpapers.gallery_save": {
        const { gallery_id, ...fields } = body;
        let gallery = galleries.find((one) => one.gallery_id === gallery_id);
        if (!gallery) {
          made += 1;
          gallery = {
            gallery_id: `g${made}`,
            pictures: [],
            assigned_device_ids: [],
            assigned_to_all_household_devices: false,
          } as unknown as (typeof galleries)[number];
          galleries.push(gallery);
        }
        Object.assign(gallery, fields);
        return {
          type: "wallpapers.gallery_saved",
          body: { gallery_id: gallery.gallery_id },
        };
      }
      case "wallpapers.gallery_remove":
        galleries.splice(
          galleries.findIndex((one) => one.gallery_id === body.gallery_id),
          1,
        );
        return { type: "wallpapers.gallery_removed", body };
      case "wallpapers.picture_remove":
        for (const gallery of galleries) {
          gallery.pictures = gallery.pictures.filter(
            (one) => one.picture_id !== body.picture_id,
          );
        }
        return { type: "wallpapers.picture_removed", body };
      case "wallpapers.pictures_reorder": {
        const gallery = galleries.find(
          (one) => one.gallery_id === body.gallery_id,
        );
        const ids = body.picture_ids as string[];
        const has = gallery?.pictures.map((one) => one.picture_id) ?? [];
        if (!gallery || [...has].sort().join() !== [...ids].sort().join()) {
          return { type: "admin.refused", body: { reason: "gallery_changed" } };
        }
        gallery.pictures.sort(
          (a, b) => ids.indexOf(a.picture_id) - ids.indexOf(b.picture_id),
        );
        return { type: "wallpapers.pictures_reordered", body };
      }
      case "wallpapers.assign":
        for (const gallery of galleries) {
          const takes = gallery.gallery_id === body.gallery_id;
          if (body.device_id === undefined) {
            gallery.assigned_to_all_household_devices = takes;
            continue;
          }
          gallery.assigned_device_ids = gallery.assigned_device_ids.filter(
            (one) => one !== body.device_id,
          );
          if (takes) {
            gallery.assigned_device_ids.push(body.device_id as string);
          }
        }
        return { type: "wallpapers.assigned", body: {} };
      default:
        throw new Error(`not a wallpaper message: ${type}`);
    }
  };

  // An upload goes by XMLHttpRequest, for its progress.
  class UploadRequest {
    status = 0;
    responseText = "";
    upload: { onprogress?: (event: object) => void } = {};
    onload?: () => void;
    path = "";
    open(method: string, path: string) {
      if (method !== "POST") throw new Error(method);
      this.path = path;
    }
    setRequestHeader() {}
    send(file: File) {
      const gallery = galleries.find((one) =>
        this.path.includes(one.gallery_id),
      );
      if (!gallery) throw new Error(this.path);
      queueMicrotask(() => {
        this.upload.onprogress?.({
          lengthComputable: true,
          loaded: 1,
          total: 2,
        });
        if (refused.has(file.name)) this.status = 415;
        else {
          uploads.push(file.name);
          const picture = {
            picture_id: `p${uploads.length}`,
            picture_path: `/wallpapers/pictures/p${uploads.length}`,
          };
          gallery.pictures.push(picture);
          this.status = 200;
          this.responseText = JSON.stringify({ picture });
        }
        this.onload?.();
      });
    }
  }
  vi.stubGlobal("XMLHttpRequest", UploadRequest);
  const bridge = {
    request: async (type: string, body: Record<string, unknown>) => {
      sent.push({ type, body });
      return { id: 1, re: 1, ...answer(type, body) };
    },
  } as unknown as Bridge;
  const changes = () =>
    sent.filter((one) => one.type !== "wallpapers.galleries_read");
  return { bridge, galleries, changes, uploads, refused };
}

const photo = (name: string) => new File(["x"], name, { type: "image/png" });

/** The page's draft with a new gallery of two pictures on the kitchen tablet. */
function withNewGallery(loaded: WallpaperGalleries): WallpaperGalleries {
  return {
    ...loaded,
    galleries: [
      ...loaded.galleries,
      {
        galleryKey: "new-1",
        name: "Trips",
        pictures: [
          { pictureKey: "new-2", file: photo("a.png") },
          { pictureKey: "new-3", file: photo("b.png") },
        ],
        deviceKeys: ["d1"],
        allHouseholdDevices: false,
        changeEveryMinutes: 15,
        membersMayAdd: true,
      },
    ],
  };
}

describe("wallpapers on the server", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("makes a gallery, assigns it and uploads, and does none of it twice", async () => {
    const server = wallpaperServer();
    const features = createServerFeaturesInterface(server.bridge);
    const loaded = await features.loadWallpapers();
    const draft = withNewGallery(loaded);

    const told: unknown[] = [];
    const saved = await features.saveWallpapers(draft, loaded, (...progress) =>
      told.push(progress),
    );
    expect(told).toEqual([
      ["new-2", 50],
      ["new-2", "stored"],
      ["new-3", 50],
      ["new-3", "stored"],
    ]);
    expect(saved.galleries).toEqual([
      {
        galleryKey: "g1",
        name: "Trips",
        pictures: [{ pictureKey: "p1" }, { pictureKey: "p2" }],
        deviceKeys: ["d1"],
        allHouseholdDevices: false,
        changeEveryMinutes: 15,
        membersMayAdd: true,
      },
    ]);
    expect(server.changes().map((one) => one.type)).toEqual([
      "wallpapers.gallery_save",
      "wallpapers.assign",
    ]);
    expect(server.uploads).toEqual(["a.png", "b.png"]);

    // A draft edited while the save ran still has the keys the page made.
    await features.saveWallpapers(draft, saved);
    expect(server.galleries).toHaveLength(1);
    expect(server.uploads).toEqual(["a.png", "b.png"]);
  });

  it("says what was not saved, and a second save sends only that", async () => {
    const server = wallpaperServer();
    server.refused.add("b.png");
    const features = createServerFeaturesInterface(server.bridge);
    const loaded = await features.loadWallpapers();
    const error = await features
      .saveWallpapers(withNewGallery(loaded), loaded)
      .catch((caught: unknown) => caught);

    expect(error).toBeInstanceOf(PartialSaveError);
    const partial = error as PartialSaveError<WallpaperGalleries>;
    expect(partial.message).toBe(
      "Saved: the gallery Trips, the gallery of Kitchen tablet, a new picture in Trips. Not saved: a new picture in Trips. b.png was not added: only JPEG, PNG and WebP photos can be added.",
    );
    // What is stored has the server's keys; only the second picture is left.
    expect(partial.stored.galleries[0]?.pictures).toEqual([
      { pictureKey: "p1" },
    ]);
    if (!partial.draft) throw new Error("no draft");
    expect(partial.draft.galleries[0]?.galleryKey).toBe("g1");
    expect(countChanges(partial.stored, partial.draft)).toBe(1);

    server.refused.clear();
    const before = server.changes().length;
    const saved = await features.saveWallpapers(partial.draft, partial.stored);
    expect(server.changes()).toHaveLength(before);
    expect(server.uploads).toEqual(["a.png", "b.png"]);
    expect(saved.galleries[0]?.pictures).toHaveLength(2);
  });

  it("removes one picture with a save, moves a device, and removes a gallery at once", async () => {
    const server = wallpaperServer();
    const features = createServerFeaturesInterface(server.bridge);
    const loaded = await features.loadWallpapers();
    const first = await features.saveWallpapers(withNewGallery(loaded), loaded);
    const trips = first.galleries[0];
    if (!trips) throw new Error("no gallery");
    const before = server.changes().length;

    const draft = {
      ...first,
      galleries: [
        { ...trips, pictures: trips.pictures.slice(1), deviceKeys: [] },
        {
          ...trips,
          galleryKey: "new-4",
          name: "Calm",
          pictures: [],
          allHouseholdDevices: true,
        },
      ],
    };
    const saved = await features.saveWallpapers(draft, first);
    // The device moves with one assignment: nothing clears it first.
    expect(server.changes().slice(before)).toEqual([
      {
        type: "wallpapers.gallery_save",
        body: expect.objectContaining({ gallery_name: "Calm" }),
      },
      { type: "wallpapers.picture_remove", body: { picture_id: "p1" } },
      {
        type: "wallpapers.assign",
        body: { gallery_id: "g2" },
      },
      {
        type: "wallpapers.assign",
        body: { gallery_id: "g2", device_id: "d1" },
      },
    ]);
    expect(saved.galleries.map((one) => one.deviceKeys)).toEqual([[], ["d1"]]);

    await features.removeWallpaperGallery("g1");
    expect(server.galleries.map((one) => one.gallery_id)).toEqual(["g2"]);
    expect(server.changes().at(-1)).toEqual({
      type: "wallpapers.gallery_remove",
      body: { gallery_id: "g1" },
    });
  });

  it("a page opened during a save waits for it, and a save undoes nothing its page did not know", async () => {
    const server = wallpaperServer();
    const features = createServerFeaturesInterface(server.bridge);
    const loaded = await features.loadWallpapers();
    const running = features.saveWallpapers(withNewGallery(loaded), loaded);
    const reopened = await features.loadWallpapers();
    expect(reopened.galleries[0]?.pictures).toHaveLength(2);
    await running;

    // Another session adds a picture and a device and changes the interval, and
    // a later read here sees it. The page still has what it loaded.
    const [gallery] = server.galleries;
    if (!gallery) throw new Error("no gallery");
    gallery.pictures.push({ picture_id: "p9", picture_path: "/p9" });
    gallery.assigned_device_ids = ["d1", "d2"];
    gallery.change_every_minutes = 60;
    await features.loadWallpapers();
    const before = server.changes().length;
    await features.saveWallpapers(
      {
        ...reopened,
        galleries: reopened.galleries.map((one) => ({ ...one, name: "Sea" })),
      },
      reopened,
    );
    expect(server.changes().slice(before)).toEqual([
      {
        type: "wallpapers.gallery_save",
        body: {
          gallery_id: "g1",
          gallery_name: "Sea",
          change_every_minutes: 60,
          members_may_add: true,
        },
      },
    ]);
  });

  /** A stored gallery Trips with p1 and p2, and the page's draft of it. */
  async function withStoredGallery() {
    const server = wallpaperServer();
    const features = createServerFeaturesInterface(server.bridge);
    const loaded = await features.loadWallpapers();
    const saved = await features.saveWallpapers(withNewGallery(loaded), loaded);
    const before = server.changes().length;
    const [gallery] = server.galleries;
    if (!gallery) throw new Error("no gallery");
    return {
      server,
      features,
      saved,
      gallery,
      sentSince: () => server.changes().slice(before),
      /** The saved value with these pictures, and other fields, in Trips. */
      edited: (
        pictures: WallpaperGalleries["galleries"][number]["pictures"],
        fields = {},
      ): WallpaperGalleries => ({
        ...saved,
        galleries: saved.galleries.map((one) => ({
          ...one,
          ...fields,
          pictures,
        })),
      }),
    };
  }
  const p1 = { pictureKey: "p1" };
  const p2 = { pictureKey: "p2" };
  const added = () => ({ pictureKey: "new-9", file: photo("c.png") });

  it("sends a new order once, after the uploads, and none without one", async () => {
    const { features, saved, server, sentSince, edited } =
      await withStoredGallery();
    // A picture is added and one removed: no order was changed.
    const plain = await features.saveWallpapers(edited([p2, added()]), saved);
    expect(sentSince().map((one) => one.type)).toEqual([
      "wallpapers.picture_remove",
    ]);
    expect(plain.galleries[0]?.pictures).toEqual([p2, { pictureKey: "p3" }]);

    // One more goes first, before it has a key of the server.
    const first = { pictureKey: "new-10", file: photo("d.png") };
    const p3 = { pictureKey: "p3" };
    const ordered = await features.saveWallpapers(
      edited([first, p3, p2]),
      plain,
    );
    expect(sentSince().slice(1)).toEqual([
      {
        type: "wallpapers.pictures_reorder",
        body: { gallery_id: "g1", picture_ids: ["p4", "p3", "p2"] },
      },
    ]);
    expect(server.uploads).toHaveLength(4);
    expect(ordered.galleries[0]?.pictures).toEqual([
      { pictureKey: "p4" },
      p3,
      p2,
    ]);
  });

  it("saves nothing when somebody else added a picture before a new order", async () => {
    const { features, saved, server, gallery, sentSince, edited } =
      await withStoredGallery();
    gallery.pictures.push({ picture_id: "p9", picture_path: "/p9" });
    const mine = added();
    const error = await features
      .saveWallpapers(edited([p2, mine, p1], { name: "Sea" }), saved)
      .catch((caught: unknown) => caught);

    expect(sentSince()).toEqual([]);
    expect(server.uploads).toHaveLength(2);
    const partial = error as PartialSaveError<WallpaperGalleries>;
    expect(partial).toBeInstanceOf(PartialSaveError);
    expect(partial.message).toBe(
      "Nothing was saved. Someone else changed the gallery Sea. This is how it is now.",
    );
    // The gallery as it is now; only the order is dropped from the draft.
    const p9 = { pictureKey: "p9" };
    expect(partial.stored.galleries[0]?.pictures).toEqual([p1, p2, p9]);
    expect(partial.draft?.galleries[0]).toMatchObject({
      name: "Sea",
      pictures: [p1, p2, p9, mine],
    });
  });

  it("keeps the new order when a picture it removes is gone already", async () => {
    const { features, saved, gallery, sentSince, edited } =
      await withStoredGallery();
    const first = await features.saveWallpapers(
      edited([p1, p2, added()]),
      saved,
    );
    // An earlier save removed p1, and its answer was lost.
    gallery.pictures = gallery.pictures.filter(
      (one) => one.picture_id !== "p1",
    );
    const p3 = { pictureKey: "p3" };
    await features.saveWallpapers(edited([p3, p2]), first);
    expect(sentSince().at(-1)).toEqual({
      type: "wallpapers.pictures_reorder",
      body: { gallery_id: "g1", picture_ids: ["p3", "p2"] },
    });
  });

  it("says what was saved when the gallery changes during the save", async () => {
    const { features, saved, server, gallery, edited } =
      await withStoredGallery();
    const { request } = server.bridge;
    server.bridge.request = ((type: string, body: never) => {
      if (type === "wallpapers.pictures_reorder") {
        gallery.pictures.push({ picture_id: "p9", picture_path: "/p9" });
      }
      return request(type as never, body);
    }) as typeof request;
    const error = await features
      .saveWallpapers(edited([p2, p1], { name: "Sea" }), saved)
      .catch((caught: unknown) => caught);

    const partial = error as PartialSaveError<WallpaperGalleries>;
    expect(partial.message).toBe(
      "Saved: the gallery Sea. Not saved: the order of the pictures in Sea. Someone else changed the gallery Sea. This is how it is now.",
    );
    if (!partial.draft) throw new Error("no draft");
    expect(partial.draft.galleries[0]?.pictures).toHaveLength(3);
    expect(countChanges(partial.stored, partial.draft)).toBe(0);
  });

  it("an upload fails when it stands still, not when it is slow", async () => {
    const server = wallpaperServer();
    const features = createServerFeaturesInterface(server.bridge);
    const loaded = await features.loadWallpapers();
    let request: { upload: { onprogress?: (event: object) => void } } = {
      upload: {},
    };
    const abort = vi.fn();
    vi.stubGlobal(
      "XMLHttpRequest",
      class {
        upload = {};
        abort = abort;
        open() {}
        setRequestHeader() {}
        send() {
          request = this;
        }
      },
    );
    vi.useFakeTimers();
    const told: unknown[] = [];
    let error: unknown;
    const saving = features
      .saveWallpapers(withNewGallery(loaded), loaded, (...progress) =>
        told.push(progress),
      )
      .catch((caught: unknown) => {
        error = caught;
      });
    await vi.advanceTimersByTimeAsync(0);
    // Five minutes, with some progress every 50 seconds.
    for (let part = 1; part <= 6; part += 1) {
      await vi.advanceTimersByTimeAsync(50_000);
      request.upload.onprogress?.({
        lengthComputable: true,
        loaded: part,
        total: 10,
      });
    }
    expect(error).toBeUndefined();
    expect(abort).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(60_000);
    await saving;
    expect(abort).toHaveBeenCalledOnce();
    expect(String(error)).toContain("The server could not be reached.");
    expect(told.at(-1)).toEqual(["new-2", "failed"]);
  });
});
