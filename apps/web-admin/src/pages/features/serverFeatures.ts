import type {
  AdminRefused,
  Bridge,
  ClipboardRetention,
  CopyRemoval,
  DatabaseCopies,
  DevicesListed,
  Envelope,
  GithubTokenState,
  ListedDevice,
  ReportPreviewed,
  ReportSent,
  ReportsListed,
  WallpaperGalleries as ServerGalleries,
  HouseholdLists as ServerLists,
  HouseholdTimers as ServerTimers,
  SettingsValues,
  SettingsWritten,
  WallpaperGallerySaved,
  WallpaperPictureAdded,
  Weekday,
} from "@heem/bridge";
import { CONNECTION_LOST, unlessLost } from "../../models/modelStates";
import { listPeopleOnServer } from "../../setup/firstRun";
import { refusalLine } from "../member/memberCalls";
import { keptCredential } from "../people/api";
import { ask } from "./ask";
import {
  type BackupCopies,
  type ClipboardHistory,
  type ConversationSettings,
  DEFAULT_CONVERSATIONS,
  type FeaturesInterface,
  type FeedbackReport,
  type FeedbackReports,
  type FeedbackSent,
  type GithubToken,
  type HouseholdList,
  type HouseholdTimer,
  isNewKey,
  type PersonRouting,
  type RoutingHow,
  type RoutingPerson,
  type RoutingRule,
  type RoutingTarget,
  type WallpaperGalleries,
  type WallpaperGallery,
} from "./features";
import { createMailboxes } from "./serverMailboxes";
import { PartialSaveError } from "./useDraft";
import {
  hasOtherPictures,
  isReordered,
  withPicturesNow,
} from "./wallpaperEdits";

// The real-server features interface for routing, feedback, wallpapers, backups,
// timers, lists and the clipboard. Email is in `serverMailboxes.ts`.

// Routing.

type ServerTarget = { device: string } | { person: string };
type ServerRule = {
  rule_id: string;
  owner: { type: "household" } | { type: "person"; person: string };
  what: "everything" | { source: { source_name: string } };
  when: "always" | { schedule: unknown };
  targets: ServerTarget[];
  arrival: "silent" | "sound" | "spoken";
};
type Window = {
  weekdays: Weekday[];
  start_minute: number;
  end_minute: number;
};

const RULES_KEY = "notification_routing_rules";
const QUIET_KEY = "quiet_hours";
const ALL_DAYS: Weekday[] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];
const HOW_OF_ARRIVAL: Record<ServerRule["arrival"], RoutingHow> = {
  silent: "silently",
  sound: "sound",
  spoken: "spoken",
};
const ARRIVAL_OF_HOW: Record<RoutingHow, ServerRule["arrival"]> = {
  silently: "silent",
  sound: "sound",
  spoken: "spoken",
};

/** Minutes since midnight as "HH:MM". */
export function timeOfMinute(minute: number): string {
  const wrapped = ((minute % 1440) + 1440) % 1440;
  const hours = String(Math.floor(wrapped / 60)).padStart(2, "0");
  const minutes = String(wrapped % 60).padStart(2, "0");
  return `${hours}:${minutes}`;
}

function minuteOfTime(time: string): number {
  const [hours = "0", minutes = "0"] = time.split(":");
  return Number(hours) * 60 + Number(minutes);
}

/** The server rule as the page shows it. Rules of other owners are not shown. */
export function routingRuleOf(
  rule: ServerRule,
  deviceById: Map<string, ListedDevice>,
  nameOfPerson: (personId: string) => string,
  ownerId: string,
): RoutingRule {
  const where: RoutingTarget[] = rule.targets.map((target) => {
    if ("person" in target) {
      return {
        targetKind: "person",
        targetName: nameOfPerson(target.person),
      };
    }
    const device = deviceById.get(target.device);
    return {
      targetKind:
        device?.kind === "personal" && device.person === ownerId
          ? "own-devices"
          : "household-devices",
      targetName: device?.name ?? target.device,
    };
  });
  return {
    ruleKey: rule.rule_id,
    what:
      rule.what === "everything" ? "Everything" : rule.what.source.source_name,
    when: rule.when === "always" ? "Always" : "On a schedule",
    where,
    how: HOW_OF_ARRIVAL[rule.arrival],
  };
}

async function readSetting(
  bridge: Bridge,
  owner: object,
  settingKey: string,
): Promise<unknown> {
  const body = (await ask(
    bridge,
    "settings.read",
    { owner, setting_keys: [settingKey] } as never,
    "settings.values",
  )) as SettingsValues;
  return body.values.find((one) => one.setting_key === settingKey)?.value;
}

async function writeSetting(
  bridge: Bridge,
  owner: object,
  settingKey: string,
  value: unknown,
): Promise<void> {
  const body = (await ask(
    bridge,
    "settings.write",
    { owner, values: [{ setting_key: settingKey, value }] } as never,
    "settings.written",
  )) as SettingsWritten;
  if (body.denied.length > 0) {
    throw new Error(`The server did not accept: ${body.denied.join(", ")}.`);
  }
}

async function listDevices(bridge: Bridge): Promise<ListedDevice[]> {
  const body = (await ask(
    bridge,
    "devices.list",
    {},
    "devices.listed",
  )) as DevicesListed;
  return body.devices;
}

type WindowsValue = { windows?: Window[] } | null | undefined;

function quietOf(value: unknown): { quietFrom: string; quietTo: string } {
  const first = (value as WindowsValue)?.windows?.[0];
  return {
    quietFrom: timeOfMinute(first?.start_minute ?? 0),
    quietTo: timeOfMinute(first?.end_minute ?? 0),
  };
}

function createRouting(bridge: Bridge) {
  // What the page last showed for each person: the base of a save.
  const bases = new Map<string, PersonRouting>();
  async function context(personEmail: string) {
    const people = (await listPeopleOnServer(bridge)).flatMap((one) =>
      one.id === undefined
        ? []
        : [{ id: one.id, name: one.name, email: one.email }],
    );
    const person = people.find((one) => one.email === personEmail);
    if (!person) throw new Error("The server does not know this person.");
    const devices = await listDevices(bridge);
    return { people, person, devices };
  }
  const allRules = async () =>
    ((await readSetting(bridge, { type: "household" }, RULES_KEY)) ??
      []) as ServerRule[];
  const ownedBy = (rule: ServerRule, personId: string) =>
    rule.owner.type === "person" && rule.owner.person === personId;

  async function load(personEmail: string): Promise<PersonRouting> {
    const { people, person, devices } = await context(personEmail);
    const deviceById = new Map(devices.map((one) => [one.device, one]));
    const nameOfPerson = (id: string) =>
      people.find((one) => one.id === id)?.name ?? id;
    const rules = (await allRules())
      .filter((rule) => ownedBy(rule, person.id))
      .map((rule) => routingRuleOf(rule, deviceById, nameOfPerson, person.id));
    const quiet = quietOf(
      await readSetting(
        bridge,
        { type: "person", person: person.id },
        QUIET_KEY,
      ),
    );
    const loaded: PersonRouting = {
      personName: person.name,
      fallbackDeviceName:
        devices.find((one) => one.person === person.id && !one.revoked)?.name ??
        "",
      ...quiet,
      rules,
    };
    bases.set(personEmail, loaded);
    return loaded;
  }

  /** A new rule from the page: its names become device and person ids. */
  function newRule(
    rule: RoutingRule,
    person: { id: string },
    people: { id: string; name: string }[],
    devices: ListedDevice[],
    taken: Set<string>,
  ): ServerRule {
    const targets = rule.where.flatMap((target): ServerTarget[] => {
      if (target.targetKind === "person") {
        const found = people.find((one) => one.name === target.targetName);
        if (!found) throw new Error(`No person called ${target.targetName}.`);
        return [{ person: found.id }];
      }
      // Names are not unique: an own device is looked for among this person's
      // devices only, and a household device among the shared ones, so a
      // rule never reaches another person's device of the same name.
      // A removed (revoked) device is never a target.
      const active = devices.filter((one) => !one.revoked);
      const own = active.filter((one) => one.person === person.id);
      const named =
        target.targetKind === "own-devices"
          ? own.find((one) => one.name === target.targetName)
          : active.find(
              (one) =>
                one.kind !== "personal" && one.name === target.targetName,
            );
      if (named) return [{ device: named.device }];
      if (target.targetKind === "own-devices" && own.length > 0) {
        return own.map((one) => ({ device: one.device }));
      }
      throw new Error(`No device called ${target.targetName}.`);
    });
    let ruleId = `${person.id}:${rule.ruleKey}`;
    while (taken.has(ruleId)) ruleId += "x";
    taken.add(ruleId);
    return {
      rule_id: ruleId,
      owner: { type: "person", person: person.id },
      what:
        rule.what === "Everything"
          ? "everything"
          : { source: { source_name: rule.what } },
      when: "always",
      targets,
      arrival: ARRIVAL_OF_HOW[rule.how],
    };
  }

  async function save(
    personEmail: string,
    routing: PersonRouting,
  ): Promise<PersonRouting> {
    const { people, person, devices } = await context(personEmail);
    // The draft is applied to what the server holds now, as a change from the
    // snapshot the page showed, so another session's edits are not undone.
    const base = bases.get(personEmail) ?? (await load(personEmail));
    const fresh = await allRules();
    const taken = new Set(fresh.map((rule) => rule.rule_id));
    const owned = fresh.filter((rule) => ownedBy(rule, person.id));
    const baseHow = new Map(base.rules.map((rule) => [rule.ruleKey, rule.how]));
    const draftKeys = new Set(routing.rules.map((rule) => rule.ruleKey));
    const nextOwned: ServerRule[] = [];
    for (const raw of owned) {
      const was = baseHow.get(raw.rule_id);
      if (was !== undefined && !draftKeys.has(raw.rule_id)) continue; // removed
      const rule = routing.rules.find((one) => one.ruleKey === raw.rule_id);
      if (rule === undefined || rule.how === was) {
        nextOwned.push(raw); // not edited here (or added by another session)
      } else if (was !== undefined && raw.arrival !== ARRIVAL_OF_HOW[was]) {
        throw new Error(
          "A rule was changed in another session. Reload to see it.",
        );
      } else {
        nextOwned.push({ ...raw, arrival: ARRIVAL_OF_HOW[rule.how] });
      }
    }
    for (const rule of routing.rules) {
      if (
        !baseHow.has(rule.ruleKey) &&
        !owned.some((one) => one.rule_id === rule.ruleKey)
      ) {
        nextOwned.push(newRule(rule, person, people, devices, taken));
      }
    }
    const personOwner = { type: "person", person: person.id };
    const storedQuiet = await readSetting(bridge, personOwner, QUIET_KEY);
    const quiet = quietOf(storedQuiet);
    const quietEdited =
      routing.quietFrom !== base.quietFrom || routing.quietTo !== base.quietTo;
    if (
      quietEdited &&
      (quiet.quietFrom !== base.quietFrom || quiet.quietTo !== base.quietTo) &&
      (quiet.quietFrom !== routing.quietFrom ||
        quiet.quietTo !== routing.quietTo)
    ) {
      throw new Error(
        "The quiet hours were changed in another session. Reload to see them.",
      );
    }
    let rulesWritten = false;
    if (JSON.stringify(nextOwned) !== JSON.stringify(owned)) {
      const others = fresh.filter((rule) => !ownedBy(rule, person.id));
      await writeSetting(bridge, { type: "household" }, RULES_KEY, [
        ...others,
        ...nextOwned,
      ]);
      rulesWritten = true;
    }
    try {
      await saveQuiet();
    } catch (error) {
      if (!rulesWritten) throw error;
      // The rules are stored: what was written is what the page shows as
      // saved now, with the permanent rule keys, and only the quiet hours
      // stay pending. No reload is needed, so a lost link cannot hide it.
      const message = error instanceof Error ? error.message : String(error);
      const deviceById = new Map(devices.map((one) => [one.device, one]));
      const nameOfPerson = (id: string) =>
        people.find((one) => one.id === id)?.name ?? id;
      const stored: PersonRouting = {
        ...base,
        rules: nextOwned.map((rule) =>
          routingRuleOf(rule, deviceById, nameOfPerson, person.id),
        ),
      };
      bases.set(personEmail, stored);
      throw new PartialSaveError(message, stored, {
        ...stored,
        quietFrom: routing.quietFrom,
        quietTo: routing.quietTo,
      });
    }
    return load(personEmail);

    async function saveQuiet(): Promise<void> {
      if (
        !quietEdited ||
        (quiet.quietFrom === routing.quietFrom &&
          quiet.quietTo === routing.quietTo)
      ) {
        return;
      }
      // The page edits only the first window: the others stay as stored.
      const [first, ...otherWindows] =
        (storedQuiet as WindowsValue)?.windows ?? [];
      const start = minuteOfTime(routing.quietFrom);
      const end = minuteOfTime(routing.quietTo) % 1440;
      await writeSetting(bridge, personOwner, QUIET_KEY, {
        windows:
          start === end
            ? otherWindows
            : [
                {
                  weekdays: first?.weekdays ?? ALL_DAYS,
                  start_minute: start,
                  end_minute: end,
                },
                ...otherWindows,
              ],
      });
    }
  }

  return {
    async listRoutingPeople(): Promise<RoutingPerson[]> {
      return (await listPeopleOnServer(bridge)).map((one) => ({
        personEmail: one.email,
        personName: one.name,
      }));
    },
    loadRouting: load,
    saveRouting: save,
  };
}

// Feedback.

/** The date of a timestamp in milliseconds, as "2026-12-01". */
function dayOf(timestamp: number): string {
  return new Date(timestamp).toISOString().slice(0, 10);
}

/** Another admin changed the report after the page read it. */
class ChangedElsewhere extends Error {}

function createFeedback(bridge: Bridge) {
  // Every report as it was read, by key and revision: a save works out its
  // changes against what the page showed, never against a newer read.
  const shown = new Map<string, FeedbackReport>();
  const shownKey = (report: FeedbackReport) =>
    `${report.reportKey}@${report.shownRevision}`;

  async function load(): Promise<FeedbackReports> {
    const listed = (await ask(
      bridge,
      "feedback.list",
      {},
      "feedback.reports",
    )) as ReportsListed;
    const open = listed.reports.filter((one) => one.status !== "sent");
    const reports = await Promise.all(
      open.map(async (one) => reportOf(one, await previewOf(one.report_key))),
    );
    return { reports };
  }

  async function previewOf(reportKey: string): Promise<ReportPreviewed> {
    return (await ask(
      bridge,
      "feedback.preview",
      { report_key: reportKey },
      "feedback.previewed",
    )) as ReportPreviewed;
  }

  /** The report as the page shows it, and remembered as what it showed. */
  function reportOf(
    one: { report_key: string; kind: string; filed_by_name: string } & {
      filed_at: number;
    },
    preview: ReportPreviewed,
  ): FeedbackReport {
    // The panel lists only what is still in the issue.
    const kept = preview.report_attachments.filter(
      (attachment) => !attachment.is_removed,
    );
    const report: FeedbackReport = {
      shownRevision: Number(preview.review_revision),
      reportKey: one.report_key,
      kind: one.kind === "bug_report" ? "bug" : "idea",
      senderName: one.filed_by_name,
      title: preview.title,
      sentOn: dayOf(one.filed_at),
      words: preview.words,
      attachedFacts: kept
        .filter((attachment) => attachment.attachment_kind === "fact")
        .map((fact) => ({
          factKey: `fact-${fact.position}`,
          label: fact.label ?? "",
          value: fact.attachment_text,
        })),
      logLines: kept
        .filter((attachment) => attachment.attachment_kind === "log_line")
        .map((line) => ({
          lineKey: `line-${line.position}`,
          text: line.attachment_text,
        })),
      repository: preview.repository,
      newIssueLink: preview.new_issue_link,
      sendState: preview.is_send_uncertain
        ? "uncertain"
        : preview.report_status === "sending"
          ? "sending"
          : "waiting",
    };
    shown.set(shownKey(report), report);
    return report;
  }

  async function send(report: FeedbackReport): Promise<FeedbackSent> {
    const answer = await bridge.request("feedback.send", {
      report_key: report.reportKey,
      // The generated type has a bigint here; the wire has a number.
      review_revision: (report.shownRevision ?? 0) as never,
      previewed_repository: report.repository,
    });
    if (answer.type === "feedback.sent") {
      return { sent: true, issueLink: (answer.body as ReportSent).issue_url };
    }
    const { reason, detail } = (answer.body ?? {}) as Partial<AdminRefused>;
    // What the server holds now says whether it can be sent again.
    const now = await previewOf(report.reportKey);
    if (now.report_status === "sent") {
      return { sent: true, issueLink: now.issue_url };
    }
    return {
      sent: false,
      report: reportOf(
        {
          report_key: report.reportKey,
          kind: now.report_kind,
          filed_by_name: now.filed_by_name,
          filed_at: now.filed_at,
        },
        now,
      ),
      problem: now.is_send_uncertain
        ? "GitHub gave no answer."
        : reason === "report_changed"
          ? "The report changed. Read it again before you send it."
          : reason === "no_git_hub_token"
            ? "You have no GitHub token any more. Add one first."
            : detail
              ? `${detail.charAt(0).toUpperCase()}${detail.slice(1)}.`
              : (refusalLine(answer) ?? "The report was not sent."),
    };
  }

  async function markReported(reportKey: string): Promise<void> {
    const answer = await bridge.request("feedback.mark_reported", {
      report_key: reportKey,
    });
    if (answer.type === "feedback.edited") return;
    if (
      answer.type === "admin.refused" &&
      (answer.body as AdminRefused).reason === "already_sent"
    ) {
      throw new Error("This report is being sent, or was sent already.");
    }
    throw new Error(
      refusalLine(answer) ?? "The server did not answer as expected.",
    );
  }

  const positionOfKey = (key: string) => Number(key.split("-")[1]);

  async function save(feedback: FeedbackReports): Promise<FeedbackReports> {
    // What the server has acknowledged so far, as "report/key", and the
    // revision that left each report at.
    const acked = new Set<string>();
    const moved = new Map<string, number>();
    try {
      await removeTrimmed(feedback, acked, moved);
    } catch (error) {
      if (error instanceof ChangedElsewhere) {
        const stored = await load();
        throw new PartialSaveError(error.message, stored, stored);
      }
      if (acked.size === 0) throw error;
      // Part of the trim is stored: that is what Discard must show. The rest
      // stays in the draft.
      const message = error instanceof Error ? error.message : String(error);
      const stillThere = (reportKey: string, key: string) =>
        !acked.has(`${reportKey}/${key}`);
      const revisionNow = (report: FeedbackReport) =>
        moved.get(report.reportKey) ?? report.shownRevision;
      const reports = feedback.reports.map((draft) => {
        const before = shown.get(shownKey(draft)) ?? draft;
        const stored = {
          ...before,
          shownRevision: revisionNow(draft),
          attachedFacts: before.attachedFacts.filter((fact) =>
            stillThere(before.reportKey, fact.factKey),
          ),
          logLines: before.logLines.filter((line) =>
            stillThere(before.reportKey, line.lineKey),
          ),
        };
        shown.set(shownKey(stored), stored);
        return stored;
      });
      throw new PartialSaveError(
        message,
        { ...feedback, reports },
        {
          ...feedback,
          reports: feedback.reports.map((draft) => ({
            ...draft,
            shownRevision: revisionNow(draft),
          })),
        },
      );
    }
    return load();
  }

  async function removeTrimmed(
    feedback: FeedbackReports,
    acked: Set<string>,
    moved: Map<string, number>,
  ): Promise<void> {
    for (const draft of feedback.reports) {
      const report = shown.get(shownKey(draft));
      if (!report) continue;
      const gone = (
        before: { factKey?: string; lineKey?: string }[],
        after: { factKey?: string; lineKey?: string }[],
      ) =>
        before
          .map((one) => one.factKey ?? one.lineKey ?? "")
          .filter(
            (key) => !after.some((one) => (one.factKey ?? one.lineKey) === key),
          )
          .map(positionOfKey);
      const factPositions = gone(report.attachedFacts, draft.attachedFacts);
      const linePositions = gone(report.logLines, draft.logLines);
      const done = (key: string) => acked.add(`${report.reportKey}/${key}`);
      let revision = report.shownRevision ?? 0;
      // Each change the server makes moves the report one revision on.
      const change = async (
        type: "feedback.remove_attachment" | "feedback.remove_logs",
        position?: number,
      ) => {
        const answer = await bridge.request(type, {
          report_key: report.reportKey,
          review_revision: revision,
          ...(position === undefined ? {} : { position }),
        } as never);
        if (
          answer.type === "admin.refused" &&
          (answer.body as { reason: string }).reason === "report_changed"
        ) {
          throw new ChangedElsewhere(
            "Someone else changed this report. This is how it is now.",
          );
        }
        if (answer.type !== "feedback.edited") {
          throw new Error(
            refusalLine(answer) ?? "The server did not answer as expected.",
          );
        }
        revision += 1;
        moved.set(report.reportKey, revision);
      };
      for (const position of factPositions) {
        await change("feedback.remove_attachment", position);
        done(`fact-${position}`);
      }
      if (draft.logLines.length === 0 && linePositions.length > 0) {
        await change("feedback.remove_logs");
        for (const position of linePositions) done(`line-${position}`);
      } else {
        for (const position of linePositions) {
          await change("feedback.remove_attachment", position);
          done(`line-${position}`);
        }
      }
    }
  }

  return {
    loadFeedback: load,
    saveFeedback: save,
    sendFeedback: send,
    markFeedbackReported: markReported,
  };
}

// The admin's own GitHub token. It goes in and is gone: no answer holds it.

const TOKEN_REFUSED: Partial<Record<AdminRefused["reason"], string>> = {
  token_not_accepted:
    "GitHub does not know this token. Copy it again, or make a new one.",
  token_lacks_right:
    "This token may not create issues. Make a new one with public_repo ticked.",
};

function createGithubToken(bridge: Bridge) {
  const stateOf = (answer: Envelope): GithubToken => {
    if (answer.type !== "feedback.token_state") {
      const { reason } = (answer.body ?? {}) as Partial<AdminRefused>;
      throw new Error(
        (reason && TOKEN_REFUSED[reason]) ??
          refusalLine(answer) ??
          "The server did not answer as expected.",
      );
    }
    const state = answer.body as GithubTokenState;
    return {
      check: state.token_check,
      login: state.github_login,
      repository: state.repository,
    };
  };
  return {
    readGithubToken: async () =>
      stateOf(await bridge.request("feedback.read_token", {})),
    saveGithubToken: async (token: string) =>
      stateOf(
        await bridge.request("feedback.set_token", { github_token: token }),
      ),
    removeGithubToken: async () =>
      stateOf(await bridge.request("feedback.remove_token", {})),
  };
}

// Timers and lists.

function weekdayWords(days: Weekday[]): string {
  const names = days.map((day) => day[0]?.toUpperCase() + day.slice(1));
  return names.length === 0 ? "" : ` on ${names.join(", ")}`;
}

function minutesWords(milliseconds: number): string {
  const minutes = Math.max(1, Math.round(milliseconds / 60_000));
  return minutes === 1 ? "1 minute" : `${minutes} minutes`;
}

function createHousehold(bridge: Bridge) {
  return {
    async loadTimers() {
      const people = await listPeopleOnServer(bridge);
      const devices = new Map(
        (await listDevices(bridge)).map((one) => [one.device, one.name]),
      );
      const body = (await ask(
        bridge,
        "timers.household_read",
        {},
        "timers.household",
      )) as ServerTimers;
      const timers: HouseholdTimer[] = body.timers.flatMap(
        ({ timer, state, remaining_ms }) => {
          // The page has timers and alarms only: reminders are not shown.
          if (timer.kind === "reminder") return [];
          // A finished or cancelled countdown is not running any more.
          if (timer.kind === "timer" && state === "done") return [];
          const setFor =
            timer.kind === "alarm"
              ? `${timeOfMinute(timer.minute_of_day ?? 0)}${weekdayWords(timer.repeat_days)}`
              : state === "paused"
                ? `${minutesWords(remaining_ms ?? 0)} left, paused`
                : minutesWords(timer.duration_ms ?? 0);
          const deviceId = timer.ring_on ?? timer.set_on;
          return [
            {
              timerKey: timer.timer_id,
              kind: timer.kind,
              label: timer.label,
              personName:
                people.find((one) => one.id === timer.set_by)?.name ?? "",
              deviceName: devices.get(deviceId) ?? deviceId,
              setFor,
              enabled: state !== "done",
            },
          ];
        },
      );
      return { timers };
    },
    async loadLists() {
      const body = (await ask(
        bridge,
        "lists.household_read",
        {},
        "lists.household",
      )) as ServerLists;
      const lists: HouseholdList[] = body.lists
        // Private lists are not shown here.
        .filter((list) => list.owner === undefined)
        .map((list) => ({
          listKey: list.list_id,
          name: list.list_name,
          entries: list.lines.map((line) => ({
            entryKey: line.item_id,
            text: line.item_text,
            done: line.ticked,
          })),
        }));
      return { lists };
    },
  };
}

// Wallpapers.

/** Stands for "all household devices" where a device's key would be. */
const HOUSEHOLD = "";

const isAssigned = (gallery: WallpaperGallery, target: string) =>
  target === HOUSEHOLD
    ? gallery.allHouseholdDevices
    : gallery.deviceKeys.includes(target);

const galleryAt = (wallpapers: WallpaperGalleries, target: string) =>
  wallpapers.galleries.find((one) => isAssigned(one, target))?.galleryKey;

/** One request of a save: what it stores, in words, and the sending of it. */
type SaveStep = { what: string; run: () => Promise<void> };

/** "the gallery Trips, a new picture in Trips (3)". */
function stepWords(steps: SaveStep[]): string {
  const counts = new Map<string, number>();
  for (const { what } of steps) counts.set(what, (counts.get(what) ?? 0) + 1);
  return [...counts]
    .map(([what, count]) => (count === 1 ? what : `${what} (${count})`))
    .join(", ");
}

const UPLOAD_REFUSALS: Record<number, string> = {
  400: "the file is empty",
  401: "sign in again",
  403: "you may not add to this gallery",
  404: "the gallery is gone",
  413: "it is over 20 MB",
  415: "only JPEG, PNG and WebP photos can be added",
};

/** A removal; what another session removed already is removed all the same. */
async function remove(
  bridge: Bridge,
  ...removal:
    | ["wallpapers.gallery_remove", { gallery_id: string }]
    | ["wallpapers.picture_remove", { picture_id: string }]
): Promise<void> {
  const [type, body] = removal;
  const answer: Envelope = await bridge.request(type, body as never);
  const expected =
    type === "wallpapers.gallery_remove"
      ? "wallpapers.gallery_removed"
      : "wallpapers.picture_removed";
  if (
    answer.type === expected ||
    (answer.type === "admin.refused" &&
      (answer.body as { reason: string }).reason === "not_found")
  ) {
    return;
  }
  throw new Error(
    refusalLine(answer) ?? "The server did not answer as expected.",
  );
}

const changedLine = (name: string) =>
  `Someone else changed the gallery ${name}. This is how it is now.`;
const removedLine = (name: string) =>
  `Someone else removed the gallery ${name}.`;

/** The server has other pictures in the gallery than the new order names. */
class GalleryChangedError extends Error {
  readonly galleryKey: string;
  constructor(galleryKey: string) {
    super("The gallery changed in the meantime.");
    this.galleryKey = galleryKey;
  }
}

/** Puts all the pictures of a gallery in this order. */
async function reorder(
  bridge: Bridge,
  galleryKey: string,
  pictureKeys: string[],
): Promise<void> {
  const answer: Envelope = await bridge.request("wallpapers.pictures_reorder", {
    gallery_id: galleryKey,
    picture_ids: pictureKeys,
  });
  if (answer.type === "wallpapers.pictures_reordered") return;
  if (
    answer.type === "admin.refused" &&
    (answer.body as { reason: string }).reason === "gallery_changed"
  ) {
    throw new GalleryChangedError(galleryKey);
  }
  throw new Error(
    refusalLine(answer) ?? "The server did not answer as expected.",
  );
}

/**
 * How long an upload may stand still before it counts as failed. There is no
 * limit on the whole of it: a large photo over a slow line is fine.
 */
const UPLOAD_STALL_MS = 60_000;

function createWallpapers(bridge: Bridge) {
  // Settles when the save that runs is done, whichever page started it.
  let running: Promise<unknown> = Promise.resolve();
  // The server's key of each gallery and picture stored from here, by the key
  // the page made. A draft that still has the old key is not stored twice.
  const storedKeys = new Map<string, string>();
  // Files just uploaded, so they are not downloaded again to be shown.
  const uploaded = new Map<string, File>();
  const paths = new Map<string, string>();

  const authorization = (): Record<string, string> => {
    const credential = keptCredential();
    return credential ? { Authorization: `Bearer ${credential}` } : {};
  };

  async function read(): Promise<WallpaperGalleries> {
    const body = (await ask(
      bridge,
      "wallpapers.galleries_read",
      {},
      "wallpapers.galleries",
    )) as ServerGalleries;
    return {
      householdDevices: body.household_devices.map((device) => ({
        deviceKey: device.device_id,
        deviceName: device.device_name,
      })),
      galleries: body.galleries.map((gallery) => ({
        galleryKey: gallery.gallery_id,
        name: gallery.gallery_name,
        pictures: gallery.pictures.map((picture) => {
          paths.set(picture.picture_id, picture.picture_path);
          return { pictureKey: picture.picture_id };
        }),
        deviceKeys: gallery.assigned_device_ids,
        allHouseholdDevices: gallery.assigned_to_all_household_devices,
        changeEveryMinutes: gallery.change_every_minutes,
        membersMayAdd: gallery.members_may_add,
      })),
    };
  }

  /** Waits for a save that still runs: no page opens on a half-done gallery. */
  async function load(): Promise<WallpaperGalleries> {
    await running;
    return read();
  }

  /** An XMLHttpRequest: `fetch` does not tell how far an upload is. */
  function post(
    path: string,
    file: File,
    onSent: (percent: number) => void,
  ): Promise<XMLHttpRequest> {
    return new Promise((resolve, reject) => {
      const request = new XMLHttpRequest();
      let stall: ReturnType<typeof setTimeout> | undefined;
      const unreachable = () => {
        clearTimeout(stall);
        reject(new Error("The server could not be reached."));
      };
      const moved = () => {
        clearTimeout(stall);
        stall = setTimeout(() => {
          unreachable();
          request.abort();
        }, UPLOAD_STALL_MS);
      };
      request.open("POST", path);
      const headers = { ...authorization(), "Content-Type": file.type };
      for (const [name, value] of Object.entries(headers)) {
        request.setRequestHeader(name, value);
      }
      request.upload.onprogress = ({ lengthComputable, loaded, total }) => {
        moved();
        if (lengthComputable) onSent(Math.round((loaded / total) * 100));
      };
      request.onload = () => {
        clearTimeout(stall);
        resolve(request);
      };
      request.onerror = unreachable;
      request.onabort = unreachable;
      moved();
      request.send(file);
    });
  }

  async function upload(
    galleryKey: string,
    file: File,
    onSent: (percent: number) => void,
  ): Promise<string> {
    const response = await post(
      `/wallpapers/galleries/${galleryKey}/pictures`,
      file,
      onSent,
    );
    if (response.status < 200 || response.status >= 300) {
      const why = UPLOAD_REFUSALS[response.status] ?? "the server refused it";
      throw new Error(`${file.name} was not added: ${why}.`);
    }
    const { picture } = JSON.parse(
      response.responseText,
    ) as WallpaperPictureAdded;
    paths.set(picture.picture_id, picture.picture_path);
    return picture.picture_id;
  }

  async function store(
    draft: WallpaperGalleries,
    base: WallpaperGalleries,
    onUpload?: Parameters<FeaturesInterface["saveWallpapers"]>[2],
  ): Promise<WallpaperGalleries> {
    if (draft.galleries.some((gallery) => gallery.name.trim() === "")) {
      throw new Error("A gallery needs a name.");
    }
    // What another session changed and this page did not edit stays.
    const fresh = await read();
    // The draft with the server's keys: what each step stores is written into it.
    const next: WallpaperGalleries = {
      ...draft,
      galleries: draft.galleries.map((gallery) => ({
        ...gallery,
        galleryKey: storedKeys.get(gallery.galleryKey) ?? gallery.galleryKey,
        name: gallery.name.trim(),
        pictures: gallery.pictures.map((picture) => {
          const key = storedKeys.get(picture.pictureKey);
          return key === undefined ? picture : { pictureKey: key };
        }),
      })),
    };
    // What the server holds, step by step.
    const stored = structuredClone(base);
    const storedGallery = (key: string) =>
      stored.galleries.find((one) => one.galleryKey === key);
    const steps: SaveStep[] = [];

    // A new order holds for the pictures the person saw. With others there now
    // nothing of the save is sent.
    const reordered = next.galleries.filter((gallery) =>
      isReordered(
        storedGallery(gallery.galleryKey)?.pictures ?? [],
        gallery.pictures,
      ),
    );
    let conflict: { saved: WallpaperGalleries; draft: WallpaperGalleries } = {
      saved: stored,
      draft: next,
    };
    const lines: string[] = [];
    for (const { galleryKey, name, pictures } of reordered) {
      const now = fresh.galleries.find((one) => one.galleryKey === galleryKey);
      // One that is gone and that this page removes too is nobody else's
      // change: an earlier save may have removed it and lost the answer.
      const known = (storedGallery(galleryKey)?.pictures ?? []).filter(
        ({ pictureKey }) =>
          [pictures, now?.pictures ?? []].some((held) =>
            held.some((one) => one.pictureKey === pictureKey),
          ),
      );
      if (now && !hasOtherPictures(known, now.pictures)) continue;
      conflict = withPicturesNow(
        conflict.saved,
        conflict.draft,
        fresh,
        galleryKey,
      );
      lines.push(now ? changedLine(name) : removedLine(name));
    }
    if (lines.length > 0) {
      throw new PartialSaveError(
        `Nothing was saved. ${lines.join(" ")}`,
        conflict.saved,
        conflict.draft,
      );
    }

    for (const gallery of next.galleries) {
      const was = base.galleries.find(
        (one) => one.galleryKey === gallery.galleryKey,
      );
      if (
        was &&
        was.name === gallery.name &&
        was.changeEveryMinutes === gallery.changeEveryMinutes &&
        was.membersMayAdd === gallery.membersMayAdd
      ) {
        continue;
      }
      steps.push({
        what: `the gallery ${gallery.name}`,
        run: async () => {
          const now = fresh.galleries.find(
            (one) => one.galleryKey === gallery.galleryKey,
          );
          // A field this page did not edit is sent as the server has it now.
          const value = <Field extends "name" | "changeEveryMinutes">(
            field: Field,
          ) =>
            was && now && was[field] === gallery[field]
              ? now[field]
              : gallery[field];
          const fields = {
            name: value("name"),
            changeEveryMinutes: value("changeEveryMinutes"),
            membersMayAdd:
              was && now && was.membersMayAdd === gallery.membersMayAdd
                ? now.membersMayAdd
                : gallery.membersMayAdd,
          };
          const isNew = isNewKey(gallery.galleryKey);
          const saved = (await ask(
            bridge,
            "wallpapers.gallery_save",
            {
              ...(isNew ? {} : { gallery_id: gallery.galleryKey }),
              gallery_name: fields.name,
              change_every_minutes: fields.changeEveryMinutes,
              members_may_add: fields.membersMayAdd,
            },
            "wallpapers.gallery_saved",
          )) as WallpaperGallerySaved;
          if (isNew) {
            storedKeys.set(gallery.galleryKey, saved.gallery_id);
            gallery.galleryKey = saved.gallery_id;
          }
          Object.assign(gallery, fields);
          const record = storedGallery(gallery.galleryKey);
          if (record) Object.assign(record, fields);
          else {
            stored.galleries.push({
              ...gallery,
              pictures: [],
              deviceKeys: [],
              allHouseholdDevices: false,
            });
          }
        },
      });
    }

    for (const was of base.galleries) {
      const gallery = next.galleries.find(
        (one) => one.galleryKey === was.galleryKey,
      );
      if (!gallery) continue;
      for (const { pictureKey } of was.pictures) {
        if (gallery.pictures.some((one) => one.pictureKey === pictureKey)) {
          continue;
        }
        steps.push({
          what: `a removed picture of ${gallery.name}`,
          run: async () => {
            await remove(bridge, "wallpapers.picture_remove", {
              picture_id: pictureKey,
            });
            const record = storedGallery(was.galleryKey);
            if (record) {
              record.pictures = record.pictures.filter(
                (one) => one.pictureKey !== pictureKey,
              );
            }
          },
        });
      }
    }

    const deviceKeys = next.householdDevices.map((device) => device.deviceKey);
    for (const target of [HOUSEHOLD, ...deviceKeys]) {
      const from = galleryAt(base, target);
      const gallery = next.galleries.find((one) => isAssigned(one, target));
      if (from === gallery?.galleryKey) continue;
      // Taken away here, but given another gallery elsewhere since: keep that.
      if (!gallery && galleryAt(fresh, target) !== from) continue;
      const name = next.householdDevices.find(
        (device) => device.deviceKey === target,
      )?.deviceName;
      steps.push({
        what: `the gallery of ${name ?? "all household devices"}`,
        run: async () => {
          await ask(
            bridge,
            "wallpapers.assign",
            {
              ...(gallery ? { gallery_id: gallery.galleryKey } : {}),
              ...(target === HOUSEHOLD ? {} : { device_id: target }),
            },
            "wallpapers.assigned",
          );
          for (const record of stored.galleries) {
            const takes = record.galleryKey === gallery?.galleryKey;
            if (target === HOUSEHOLD) record.allHouseholdDevices = takes;
            else {
              record.deviceKeys = deviceKeys.filter((key) =>
                key === target ? takes : record.deviceKeys.includes(key),
              );
            }
          }
        },
      });
    }

    // The uploads after the rest: they are what most likely fails.
    for (const gallery of next.galleries) {
      for (const picture of gallery.pictures) {
        const { file, pictureKey } = picture;
        if (!file) continue;
        steps.push({
          what: `a new picture in ${gallery.name}`,
          run: async () => {
            const key = await upload(gallery.galleryKey, file, (percent) =>
              onUpload?.(pictureKey, percent),
            ).catch((error: unknown) => {
              onUpload?.(pictureKey, "failed");
              throw error;
            });
            onUpload?.(pictureKey, "stored");
            storedKeys.set(pictureKey, key);
            uploaded.set(key, file);
            gallery.pictures = gallery.pictures.map((one) =>
              one.pictureKey === pictureKey ? { pictureKey: key } : one,
            );
            storedGallery(gallery.galleryKey)?.pictures.push({
              pictureKey: key,
            });
          },
        });
      }
    }

    // The orders at the very end: they name every picture the gallery then has,
    // and a new one has its key only after its upload.
    for (const gallery of reordered) {
      steps.push({
        what: `the order of the pictures in ${gallery.name}`,
        run: async () => {
          await reorder(
            bridge,
            gallery.galleryKey,
            gallery.pictures.map((one) => one.pictureKey),
          );
          const record = storedGallery(gallery.galleryKey);
          if (record) record.pictures = [...gallery.pictures];
        },
      });
    }

    let done = 0;
    try {
      for (const step of steps) {
        await step.run();
        done += 1;
      }
    } catch (error) {
      if (error instanceof GalleryChangedError) {
        // Somebody was in between the look at the start and now.
        const { galleryKey } = error;
        const now = await read().catch(() => undefined);
        const { saved, draft: left } = now
          ? withPicturesNow(stored, next, now, galleryKey)
          : { saved: stored, draft: next };
        const { name = "" } =
          next.galleries.find((one) => one.galleryKey === galleryKey) ?? {};
        const words =
          done === 0
            ? "Nothing was saved."
            : `Saved: ${stepWords(steps.slice(0, done))}. Not saved: ${stepWords(steps.slice(done))}.`;
        // Without a second look it is only known that it changed.
        let why = `Someone else changed the gallery ${name}.`;
        if (now) {
          const isThere = now.galleries.some(
            (one) => one.galleryKey === galleryKey,
          );
          why = isThere ? changedLine(name) : removedLine(name);
        }
        throw new PartialSaveError(`${words} ${why}`, saved, left);
      }
      if (done === 0) throw error;
      const why = error instanceof Error ? error.message : String(error);
      throw new PartialSaveError(
        `Saved: ${stepWords(steps.slice(0, done))}. Not saved: ${stepWords(steps.slice(done))}. ${why}`,
        stored,
        next,
      );
    }
    // All of it is stored, also when it cannot be read back now.
    return read().catch(() => stored);
  }

  return {
    loadWallpapers: load,
    saveWallpapers(...save: Parameters<typeof store>) {
      const saved = store(...save);
      running = saved.catch(() => undefined);
      return saved;
    },
    async removeWallpaperGallery(galleryKey: string) {
      await remove(bridge, "wallpapers.gallery_remove", {
        gallery_id: galleryKey,
      });
    },
    async readWallpaperPicture(pictureKey: string) {
      const file = uploaded.get(pictureKey);
      if (file) {
        uploaded.delete(pictureKey);
        return file;
      }
      const path = paths.get(pictureKey);
      if (path === undefined) return undefined;
      const response = await fetch(path, { headers: authorization() });
      return response.ok ? response.blob() : undefined;
    },
  };
}

// Backups.

/**
 * The local day and time of a timestamp, as "2026-12-01 14:05": two copies of
 * one day are told apart by the time.
 */
function dayAndTimeOf(timestamp: number): string {
  const moment = new Date(timestamp);
  const two = (value: number) => String(value).padStart(2, "0");
  const day = `${moment.getFullYear()}-${two(moment.getMonth() + 1)}-${two(moment.getDate())}`;
  return `${day} ${two(moment.getHours())}:${two(moment.getMinutes())}`;
}

function createBackups(bridge: Bridge) {
  // The period the server last gave: a removal answers with the copies only.
  let removalAfterDays: number | null = null;

  const copiesOf = (body: unknown): BackupCopies => ({
    copies: (body as DatabaseCopies).copies.map((copy) => ({
      copyKey: copy.file_name,
      madeOn: dayAndTimeOf(copy.made_at),
      version: copy.version,
      sizeBytes: Number(copy.size_bytes),
    })),
    autoRemoveAfterDays: removalAfterDays,
  });

  async function load(): Promise<BackupCopies> {
    const removal = (await ask(
      bridge,
      "update.copy_removal.get",
      {},
      "update.copy_removal",
    )) as CopyRemoval;
    removalAfterDays = removal.removal_after_days;
    return copiesOf(
      await ask(
        bridge,
        "update.database_copies.list",
        {},
        "update.database_copies",
      ),
    );
  }

  return {
    loadBackups: load,
    // The period is all a save changes: copies are removed one by one.
    async saveBackups(backups: BackupCopies) {
      await ask(
        bridge,
        "update.copy_removal.set",
        { removal_after_days: backups.autoRemoveAfterDays },
        "update.copy_removal",
      );
      return load();
    },
    async removeBackupCopy(copyKey: string) {
      return copiesOf(
        await ask(
          bridge,
          "update.database_copies.remove",
          { file_name: copyKey },
          "update.database_copies",
        ),
      );
    },
  };
}

// Clipboard.

function createClipboard(bridge: Bridge) {
  async function send(
    type: "clipboard.retention_read" | "clipboard.retention_write",
    body: Parameters<Bridge["request"]>[1],
  ): Promise<ClipboardHistory> {
    const retention = (await ask(
      bridge,
      type,
      body,
      "clipboard.retention",
    )) as ClipboardRetention;
    return {
      historyLimit: retention.history_limit,
      keptItemCount: Number(retention.kept_item_count),
      keptTextBytes: Number(retention.kept_text_bytes),
    };
  }

  return {
    loadClipboard: () => send("clipboard.retention_read", {}),
    saveClipboard: ({ historyLimit }: ClipboardHistory) =>
      send("clipboard.retention_write", { history_limit: historyLimit }),
  };
}

// Conversations.

const MODE_KEY = "conversation_mode";
const SILENCE_KEY = "conversation_silence_seconds";

function createConversations(bridge: Bridge) {
  const owner = { type: "household" } as const;
  const loadConversations = async (): Promise<ConversationSettings> => {
    const { values } = (await ask(
      bridge,
      "settings.read",
      { owner, setting_keys: [MODE_KEY, SILENCE_KEY] } as never,
      "settings.values",
    )) as SettingsValues;
    const stored = (key: string) =>
      values.find((one) => one.setting_key === key)?.value;
    const silence = stored(SILENCE_KEY);
    return {
      mode:
        stored(MODE_KEY) === "continuous"
          ? "continuous"
          : DEFAULT_CONVERSATIONS.mode,
      silenceSeconds:
        typeof silence === "number"
          ? String(silence)
          : DEFAULT_CONVERSATIONS.silenceSeconds,
    };
  };
  return {
    loadConversations,
    async saveConversations({ mode, silenceSeconds }: ConversationSettings) {
      const { denied } = (await ask(
        bridge,
        "settings.write",
        {
          owner,
          values: [
            { setting_key: MODE_KEY, value: mode },
            { setting_key: SILENCE_KEY, value: Number(silenceSeconds) },
          ],
        } as never,
        "settings.written",
      )) as SettingsWritten;
      const now = await loadConversations();
      if (denied.length > 0) {
        throw new PartialSaveError(
          "The server did not save every change.",
          now,
        );
      }
      return now;
    },
  };
}

const NO_WRITE = "The server has no message to change this yet.";

/** A lost change: the server may have stored it before the connection went. */
export const CHANGE_LOST =
  "The connection to the server was lost. Your change may have been saved. Reload the page to check.";

/** `change`, with {@link CHANGE_LOST} as its line when the connection was lost. */
function changing<Args extends unknown[], T>(
  change: (...args: Args) => Promise<T>,
) {
  return async (...args: Args): Promise<T> => {
    try {
      return await change(...args);
    } catch (error) {
      // The same error: a partly stored save carries what was stored, and its
      // line ends with the reason.
      if (error instanceof Error) {
        error.message = error.message.replace(CONNECTION_LOST, CHANGE_LOST);
      }
      throw error;
    }
  };
}

/**
 * The features of the real server: routing, feedback, wallpapers, backups,
 * timers, lists, email, the clipboard and conversations. Timers and lists are read-only: the
 * server has no admin write message for them.
 */
export function createServerFeaturesInterface(
  connection: Bridge,
): FeaturesInterface {
  // Every request ends, also when the connection drops before the answer.
  const bridge: Bridge = {
    ...connection,
    request: (type, body) =>
      unlessLost(connection, connection.request(type, body)),
  };
  const household = createHousehold(bridge);
  const routing = createRouting(bridge);
  const feedback = createFeedback(bridge);
  const githubToken = createGithubToken(bridge);
  const wallpapers = createWallpapers(bridge);
  const backups = createBackups(bridge);
  const mailboxes = createMailboxes(bridge);
  const clipboard = createClipboard(bridge);
  const conversations = createConversations(bridge);
  return {
    canEdit: { timers: false, lists: false },
    ...routing,
    saveRouting: changing(routing.saveRouting),
    ...feedback,
    saveFeedback: changing(feedback.saveFeedback),
    sendFeedback: changing(feedback.sendFeedback),
    markFeedbackReported: changing(feedback.markFeedbackReported),
    readGithubToken: githubToken.readGithubToken,
    saveGithubToken: changing(githubToken.saveGithubToken),
    removeGithubToken: changing(githubToken.removeGithubToken),
    ...wallpapers,
    saveWallpapers: changing(wallpapers.saveWallpapers),
    removeWallpaperGallery: changing(wallpapers.removeWallpaperGallery),
    ...backups,
    saveBackups: changing(backups.saveBackups),
    removeBackupCopy: changing(backups.removeBackupCopy),
    ...household,
    ...mailboxes,
    saveMailbox: changing(mailboxes.saveMailbox),
    saveHouseholdKeptDays: changing(mailboxes.saveHouseholdKeptDays),
    removeMailbox: changing(mailboxes.removeMailbox),
    ...clipboard,
    saveClipboard: changing(clipboard.saveClipboard),
    ...conversations,
    saveConversations: changing(conversations.saveConversations),
    async saveTimers() {
      throw new Error(NO_WRITE);
    },
    async saveLists() {
      throw new Error(NO_WRITE);
    },
  };
}
