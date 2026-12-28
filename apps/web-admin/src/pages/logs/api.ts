import type {
  AdminAccessEntry,
  Bridge,
  ListedDevice,
  LogFilter,
  LogPagePosition,
  RequestTimelineEntry,
  SettingChangeLogEntry,
  SummoningDecisionEntry,
} from "@heem/bridge";
import { listPeopleOnServer, type Person } from "../../setup/firstRun";
import type { SettingScope } from "./rows";

const PAGE_SIZE = 200;

/** One page of a log, newest first, and whether older entries exist. */
export type LogPage<T> = { rows: T[]; olderEntriesExist: boolean };

/**
 * The calls of the log pages. Each list is newest first, 200 a page. Pass
 * the position of the last row as `before` to read the next, older page.
 */
export type LogsApi = {
  listTimelines(
    filter: LogFilter,
    before?: LogPagePosition,
  ): Promise<LogPage<RequestTimelineEntry>>;
  /** One request, also when it is too old for the first page. */
  getTimeline(id: number): Promise<RequestTimelineEntry | undefined>;
  listSummoning(
    filter: LogFilter,
    before?: LogPagePosition,
  ): Promise<LogPage<SummoningDecisionEntry>>;
  listSettingChanges(
    filter: LogFilter,
    before?: LogPagePosition,
    settingScope?: SettingScope,
  ): Promise<LogPage<SettingChangeLogEntry>>;
  undoSettingChange(settingChangeId: number): Promise<void>;
  listAdminAccess(
    filter: LogFilter,
    before?: LogPagePosition,
  ): Promise<LogPage<AdminAccessEntry>>;
  listPeople(): Promise<Person[]>;
  listDevices(): Promise<{ id: string; name: string }[]>;
};

/** One line for a reply that is not the one asked for. */
function refusal(answer: { type: string; body: unknown }): Error {
  if (answer.type === "permission.denied") {
    return new Error("Only an admin may read the logs.");
  }
  const { reason, detail } = (answer.body ?? {}) as {
    reason?: string;
    detail?: string;
  };
  if (answer.type === "admin.refused") {
    return new Error(
      `The server refused this${reason ? `: ${reason}` : ""}${detail ? ` (${detail})` : "."}`,
    );
  }
  return new Error("The server did not answer as expected.");
}

/** The logs of the real server. Rejects with one line when it refuses. */
export function createServerLogsApi(bridge: Bridge): LogsApi {
  return {
    async listTimelines(filter, before) {
      const answer = await bridge.request("logs.list_timelines", {
        filter,
        ...(before ? { before } : {}),
      });
      if (answer.type !== "logs.timelines") throw refusal(answer);
      const body = answer.body as {
        timelines?: RequestTimelineEntry[];
        older_entries_exist?: boolean;
      };
      return {
        rows: body.timelines ?? [],
        olderEntriesExist: body.older_entries_exist ?? false,
      };
    },
    async getTimeline(id) {
      const answer = await bridge.request("logs.list_timelines", {
        filter: {},
        request_timeline_id: id,
      });
      if (answer.type !== "logs.timelines") throw refusal(answer);
      return (answer.body as { timelines?: RequestTimelineEntry[] })
        .timelines?.[0];
    },
    async listSummoning(filter, before) {
      const answer = await bridge.request("logs.list_summoning", {
        filter,
        ...(before ? { before } : {}),
      });
      if (answer.type !== "logs.summoning") throw refusal(answer);
      const body = answer.body as {
        decisions?: SummoningDecisionEntry[];
        older_entries_exist?: boolean;
      };
      return {
        rows: body.decisions ?? [],
        olderEntriesExist: body.older_entries_exist ?? false,
      };
    },
    async listSettingChanges(filter, before, settingScope) {
      const answer = await bridge.request("logs.list_setting_changes", {
        filter,
        ...(settingScope ? { setting_scope: settingScope } : {}),
        ...(before ? { before } : {}),
      });
      if (answer.type !== "logs.setting_changes") throw refusal(answer);
      const body = answer.body as {
        changes?: SettingChangeLogEntry[];
        older_entries_exist?: boolean;
      };
      return {
        rows: body.changes ?? [],
        olderEntriesExist: body.older_entries_exist ?? false,
      };
    },
    async undoSettingChange(settingChangeId) {
      const answer = await bridge.request("logs.undo_setting_change", {
        setting_change_id: settingChangeId,
      });
      if (answer.type !== "logs.setting_change_undone") throw refusal(answer);
    },
    async listAdminAccess(filter, before) {
      const answer = await bridge.request("logs.list_admin_access", {
        filter,
        ...(before ? { before } : {}),
      });
      if (answer.type !== "logs.admin_access") throw refusal(answer);
      const body = answer.body as {
        entries?: AdminAccessEntry[];
        older_entries_exist?: boolean;
      };
      return {
        rows: body.entries ?? [],
        olderEntriesExist: body.older_entries_exist ?? false,
      };
    },
    listPeople: () => listPeopleOnServer(bridge),
    async listDevices() {
      const answer = await bridge.request("devices.list", {});
      if (answer.type !== "devices.listed") throw refusal(answer);
      const devices =
        (answer.body as { devices?: ListedDevice[] }).devices ?? [];
      return devices.map((one) => ({ id: one.device, name: one.name }));
    },
  };
}

const HOUR = 3_600_000;

/** Logs in memory, for the dev mock and the tests. */
export function createFakeLogsApi(
  now: number = Date.now(),
  moreDecisions: SummoningDecisionEntry[] = [],
): LogsApi {
  const people: Person[] = [
    {
      id: "p1",
      name: "alex",
      email: "alex@home.test",
      role: "Admin",
    },
    {
      id: "p2",
      name: "sam",
      email: "sam@home.test",
      role: "Member",
    },
  ];
  const devices = [
    { id: "d1", name: "Kitchen tablet" },
    { id: "d2", name: "Lounge voice page" },
  ];
  const timelines: RequestTimelineEntry[] = [
    {
      request_timeline_id: 1,
      finished_at: now - HOUR,
      device: "d2",
      person: "p2",
      steps: [
        { step_kind: "speech_ended", at_ms: 0 },
        { step_kind: "model_answered", at_ms: 400 },
        { step_kind: "reply_spoken", at_ms: 1300 },
      ],
      screens: [{ screen_number: 1, rounds_needed: 2, shown_at_ms: 820 }],
      tool_calls: [
        {
          tool_name: "weather_forecast",
          started_at_ms: 120,
          ended_at_ms: 370,
          outcome: "done",
        },
        {
          tool_name: "web_search",
          started_at_ms: 450,
          ended_at_ms: 700,
          outcome: "timed_out",
        },
      ],
      was_typed: false,
      words: {
        asked_text: "What is the weather tomorrow?",
        answer_text: "Twelve degrees, with rain after three.",
      },
    },
    {
      request_timeline_id: 3,
      finished_at: now - 1.2 * HOUR,
      device: "d2",
      person: "p1",
      steps: [
        { step_kind: "assistant_asked", at_ms: 0 },
        { step_kind: "assistant_first_text", at_ms: 520 },
        { step_kind: "finished", at_ms: 900 },
      ],
      screens: [],
      tool_calls: [
        {
          tool_name: "list_add_item",
          started_at_ms: 180,
          ended_at_ms: 210,
          outcome: "done",
        },
      ],
      was_typed: true,
      words: {
        asked_text: "Add milk to the shopping list",
        answer_text: "Milk is on the list.",
      },
    },
    {
      request_timeline_id: 2,
      finished_at: now - 30 * HOUR,
      device: "d1",
      steps: [
        { step_kind: "speech_ended", at_ms: 0 },
        { step_kind: "reply_spoken", at_ms: 700 },
      ],
      screens: [],
      tool_calls: [],
      was_typed: false,
    },
  ];
  const decisions: SummoningDecisionEntry[] = [
    {
      decision_id: 1,
      decided_at: now - 2 * HOUR,
      device: "d1",
      person: "p1",
      from_state: "thinking",
      to_state: "thinking",
      reason_code: "speaker_recognised",
      reason_text: "speaker recognised",
      score: { score_percent: 74, needed_percent: 60 },
    },
    {
      decision_id: 2,
      decided_at: now - 3 * HOUR,
      device: "d2",
      from_state: "idle",
      to_state: "idle",
      reason_code: "wake_word_nearly_heard",
      reason_text: "nearly the wake word, did not wake",
      score: {
        score_percent: 68,
        needed_percent: 80,
        heard_words: "Hey, chef",
      },
    },
    ...moreDecisions,
  ];
  const access: AdminAccessEntry[] = [
    {
      admin_access_entry_id: 1,
      accessed_at: now - HOUR,
      admin_person: "p1",
      admin_device: "d1",
      accessed_person: "p2",
      access_kind: "read",
      request_type: "people.get",
    },
  ];
  let changes: SettingChangeLogEntry[] = [
    {
      setting_change_id: 1,
      changed_at: now - HOUR,
      changed_by: "p1",
      changed_from_device: "d1",
      setting_scope: "person",
      owner_key: "p2",
      setting_key: "wake_word",
      old_value: "heem",
      new_value: "computer",
      undoable: true,
      undone: false,
    },
    {
      setting_change_id: 2,
      changed_at: now - 2 * HOUR,
      changed_by: "p1",
      setting_scope: "household",
      owner_key: "",
      setting_key: "night_mode",
      new_value: true,
      undoable: false,
      not_undoable_reason: "It was set by the server.",
      undone: false,
    },
    {
      setting_change_id: 3,
      changed_at: now - 3 * HOUR,
      changed_by: "p2",
      changed_from_device: "d1",
      setting_scope: "device",
      owner_key: "d1",
      setting_key: "glass_level",
      old_value: "clear",
      new_value: "thicker",
      undoable: true,
      undone: false,
    },
  ];
  // Like the server: person, device and time apply to every list, the
  // entries come newest first (ties by id), 200 a page, after `before`.
  const narrow = <T>(
    rows: T[],
    filter: LogFilter,
    before: LogPagePosition | undefined,
    row: {
      at: (one: T) => number;
      id: (one: T) => number;
      people: (one: T) => (string | undefined)[];
      device: (one: T) => string | undefined;
    },
  ): LogPage<T> => {
    const older = rows
      .filter(
        (one) =>
          (!filter.person || row.people(one).includes(filter.person)) &&
          (!filter.device || row.device(one) === filter.device) &&
          (filter.since === undefined || row.at(one) >= filter.since) &&
          (filter.until === undefined || row.at(one) <= filter.until) &&
          (!before ||
            row.at(one) < before.at ||
            (row.at(one) === before.at && row.id(one) < before.entry_id)),
      )
      .sort((a, b) => row.at(b) - row.at(a) || row.id(b) - row.id(a));
    return {
      rows: older.slice(0, PAGE_SIZE),
      olderEntriesExist: older.length > PAGE_SIZE,
    };
  };
  return {
    async listTimelines(filter, before) {
      return narrow(timelines, filter, before, {
        at: (one) => one.finished_at,
        id: (one) => one.request_timeline_id,
        people: (one) => [one.person],
        device: (one) => one.device,
      });
    },
    async getTimeline(id) {
      return timelines.find((one) => one.request_timeline_id === id);
    },
    async listSummoning(filter, before) {
      return narrow(decisions, filter, before, {
        at: (one) => one.decided_at,
        id: (one) => one.decision_id,
        people: (one) => [one.person],
        device: (one) => one.device,
      });
    },
    async listSettingChanges(filter, before, settingScope) {
      const ofKind = changes.filter(
        (one) => !settingScope || one.setting_scope === settingScope,
      );
      return narrow(ofKind, filter, before, {
        at: (one) => one.changed_at,
        id: (one) => one.setting_change_id,
        people: (one) => [one.changed_by],
        device: (one) => one.changed_from_device,
      });
    },
    async undoSettingChange(settingChangeId) {
      const found = changes.find(
        (one) => one.setting_change_id === settingChangeId,
      );
      if (!found?.undoable || found.undone) {
        throw new Error("The server refused this: not undoable.");
      }
      const next = Math.max(...changes.map((one) => one.setting_change_id)) + 1;
      changes = [
        {
          ...found,
          setting_change_id: next,
          changed_at: Date.now(),
          old_value: found.new_value,
          new_value: found.old_value,
          undoable: true,
          not_undoable_reason: undefined,
          undoes_setting_change_id: found.setting_change_id,
        },
        ...changes.map((one) =>
          one === found ? { ...one, undone: true } : one,
        ),
      ];
    },
    async listAdminAccess(filter, before) {
      return narrow(access, filter, before, {
        at: (one) => one.accessed_at,
        id: (one) => one.admin_access_entry_id,
        people: (one) => [one.admin_person, one.accessed_person],
        device: (one) => one.admin_device,
      });
    },
    async listPeople() {
      return people;
    },
    async listDevices() {
      return devices;
    },
  };
}
