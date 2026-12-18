import type {
  Bridge,
  DevicesListed,
  Envelope,
  ListedDevice,
  ReportPreviewed,
  ReportsListed,
  HouseholdLists as ServerLists,
  HouseholdTimers as ServerTimers,
  SettingsValues,
  SettingsWritten,
  Weekday,
} from "@heem/bridge";
import { listPeopleOnServer } from "../../setup/firstRun";
import { refusalLine } from "../member/memberCalls";
import type {
  FeaturesInterface,
  FeedbackReport,
  FeedbackReports,
  HouseholdList,
  HouseholdTimer,
  PersonRouting,
  RoutingHow,
  RoutingPerson,
  RoutingRule,
  RoutingTarget,
} from "./features";
import { PartialSaveError } from "./useDraft";

// The real-server features interface for routing, feedback, timers and lists.
// Wallpapers, backups, email and clipboard load empty and cannot be saved.

/** The answer's body, or a rejection with one line when it is another reply. */
async function ask(
  bridge: Bridge,
  type: Parameters<Bridge["request"]>[0],
  body: Parameters<Bridge["request"]>[1],
  expected: string,
): Promise<unknown> {
  const answer: Envelope = await bridge.request(type, body);
  if (answer.type !== expected) {
    throw new Error(
      refusalLine(answer) ?? "The server did not answer as expected.",
    );
  }
  return answer.body;
}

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

type ParsedBody = {
  words: string;
  facts: { label: string; value: string }[];
  logs: string[];
};

/** The issue text as the server builds it: words, facts and log lines. */
export function parseIssueBody(body: string): ParsedBody {
  // Only the server's own complete section headers end the words: a heading
  // the author wrote stays part of them.
  const [head = "", ...sections] = body.split(
    /\n## (?=Attached automatically\n\n- |Recent logs \(\d+ lines\)\n\n```\n)/,
  );
  const parsed: ParsedBody = {
    words: head.split("\n\n").slice(1).join("\n\n").trim(),
    facts: [],
    logs: [],
  };
  for (const section of sections) {
    if (section.startsWith("Attached automatically")) {
      for (const line of section.split("\n")) {
        if (!line.startsWith("- ")) continue;
        const at = line.indexOf(": ");
        parsed.facts.push({
          label: line.slice(2, at),
          value: line.slice(at + 2),
        });
      }
    } else if (section.startsWith("Recent logs")) {
      const fenced = section.split("```\n")[1] ?? "";
      parsed.logs = fenced.replace(/\n$/, "").split("\n").filter(Boolean);
    }
  }
  return parsed;
}

/** The date of a timestamp in milliseconds, as "2026-12-01". */
function dayOf(timestamp: number): string {
  return new Date(timestamp).toISOString().slice(0, 10);
}

function createFeedback(bridge: Bridge) {
  // The preview lists only what is not removed. The server numbers the
  // attachments from 0 and keeps removed ones, so the positions removed in this
  // session are kept here to give the visible ones their real position.
  const removedPositions = new Map<string, Set<number>>();
  const removedOf = (reportKey: string) => {
    const known = removedPositions.get(reportKey) ?? new Set<number>();
    removedPositions.set(reportKey, known);
    return known;
  };
  const positionsOf = (reportKey: string, count: number) => {
    const removed = removedOf(reportKey);
    const positions: number[] = [];
    for (let at = 0; positions.length < count; at += 1) {
      if (!removed.has(at)) positions.push(at);
    }
    return positions;
  };

  async function load(): Promise<FeedbackReports> {
    const listed = (await ask(
      bridge,
      "feedback.list",
      {},
      "feedback.reports",
    )) as ReportsListed;
    const open = listed.reports.filter((one) => one.status !== "sent");
    const reports = await Promise.all(
      open.map(async (one): Promise<FeedbackReport> => {
        const preview = (await ask(
          bridge,
          "feedback.preview",
          { report_key: one.report_key },
          "feedback.previewed",
        )) as ReportPreviewed;
        const parsed = parseIssueBody(preview.body);
        const positions = positionsOf(
          one.report_key,
          parsed.facts.length + parsed.logs.length,
        );
        return {
          reportKey: one.report_key,
          kind: one.kind === "bug_report" ? "bug" : "idea",
          senderName: one.filed_by_name,
          title: preview.title,
          sentOn: dayOf(one.filed_at),
          words: parsed.words,
          attachedFacts: parsed.facts.map((fact, at) => ({
            factKey: `fact-${positions[at]}`,
            label: fact.label,
            value: fact.value,
          })),
          logLines: parsed.logs.map((text, at) => ({
            lineKey: `line-${positions[parsed.facts.length + at]}`,
            text,
          })),
        };
      }),
    );
    // The server has no read for the token: Send is not offered yet.
    return { reports, githubTokenSet: false };
  }

  const positionOfKey = (key: string) => Number(key.split("-")[1]);

  async function save(feedback: FeedbackReports): Promise<FeedbackReports> {
    const fresh = await load();
    // What the server has acknowledged so far, as "report/key".
    const acked = new Set<string>();
    try {
      await removeTrimmed(fresh, feedback, acked);
    } catch (error) {
      if (acked.size === 0) throw error;
      // Part of the trim is stored: that is what Discard must show. The rest
      // stays in the draft.
      const message = error instanceof Error ? error.message : String(error);
      const stillThere = (reportKey: string, key: string) =>
        !acked.has(`${reportKey}/${key}`);
      throw new PartialSaveError(message, {
        ...fresh,
        reports: fresh.reports.map((report) => ({
          ...report,
          attachedFacts: report.attachedFacts.filter((fact) =>
            stillThere(report.reportKey, fact.factKey),
          ),
          logLines: report.logLines.filter((line) =>
            stillThere(report.reportKey, line.lineKey),
          ),
        })),
      });
    }
    return load();
  }

  async function removeTrimmed(
    fresh: FeedbackReports,
    feedback: FeedbackReports,
    acked: Set<string>,
  ): Promise<void> {
    for (const report of fresh.reports) {
      const draft = feedback.reports.find(
        (one) => one.reportKey === report.reportKey,
      );
      if (!draft) continue;
      const removed = removedOf(report.reportKey);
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
      const done = (position: number, key: string) => {
        removed.add(position);
        acked.add(`${report.reportKey}/${key}`);
      };
      for (const position of factPositions) {
        await ask(
          bridge,
          "feedback.remove_attachment",
          { report_key: report.reportKey, position },
          "feedback.edited",
        );
        done(position, `fact-${position}`);
      }
      if (draft.logLines.length === 0 && linePositions.length > 0) {
        await ask(
          bridge,
          "feedback.remove_logs",
          { report_key: report.reportKey },
          "feedback.edited",
        );
        for (const position of linePositions)
          done(position, `line-${position}`);
      } else {
        for (const position of linePositions) {
          await ask(
            bridge,
            "feedback.remove_attachment",
            { report_key: report.reportKey, position },
            "feedback.edited",
          );
          done(position, `line-${position}`);
        }
      }
    }
  }

  return { loadFeedback: load, saveFeedback: save };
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

const NO_WRITE = "The server has no message to change this yet.";

/**
 * The features of the real server: routing, feedback, timers and lists. The
 * other pages load empty and cannot be saved. Timers and lists are read-only:
 * the server has no admin write message for them.
 */
export function createServerFeaturesInterface(
  bridge: Bridge,
): FeaturesInterface {
  const household = createHousehold(bridge);
  return {
    canEdit: { timers: false, lists: false },
    ...createRouting(bridge),
    ...createFeedback(bridge),
    ...household,
    async saveTimers() {
      throw new Error(NO_WRITE);
    },
    async saveLists() {
      throw new Error(NO_WRITE);
    },
    // Wallpapers, backups, email and clipboard have no server message yet:
    // they load empty and cannot be saved.
    async loadWallpapers() {
      return { galleries: [], householdDeviceNames: [] };
    },
    async saveWallpapers() {
      throw new Error(NO_WRITE);
    },
    async removeWallpaperGallery() {
      throw new Error(NO_WRITE);
    },
    async loadBackups() {
      return { copies: [], autoRemoveAfterDays: null };
    },
    async saveBackups() {
      throw new Error(NO_WRITE);
    },
    async removeBackupCopy() {
      throw new Error(NO_WRITE);
    },
    async loadEmail() {
      return { accountAddress: "", keepNewEmailsDays: 0 };
    },
    async saveEmail() {
      throw new Error(NO_WRITE);
    },
    async loadClipboard() {
      return {
        historyLimit: "forever",
        syncPasswordManagerCopies: false,
        sizeLimitMegabytes: 0,
      };
    },
    async saveClipboard() {
      throw new Error(NO_WRITE);
    },
  };
}
