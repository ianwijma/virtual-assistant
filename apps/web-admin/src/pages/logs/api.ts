import type {
  AdminAccessEntry,
  Bridge,
  ListedDevice,
  LogFilter,
  RequestTimelineEntry,
  SettingChangeLogEntry,
  SummoningDecisionEntry,
} from "@heem/bridge";
import { listPeopleOnServer, type Person } from "../../setup/firstRun";

/**
 * The calls of the log pages. Each list is newest first, at most 200.
 * Only the newest 200 are read: there is no paging yet (the design is silent).
 */
export type LogsApi = {
  listTimelines(filter: LogFilter): Promise<RequestTimelineEntry[]>;
  listSummoning(filter: LogFilter): Promise<SummoningDecisionEntry[]>;
  listSettingChanges(filter: LogFilter): Promise<SettingChangeLogEntry[]>;
  undoSettingChange(settingChangeId: number): Promise<void>;
  listAdminAccess(filter: LogFilter): Promise<AdminAccessEntry[]>;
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
    async listTimelines(filter) {
      const answer = await bridge.request("logs.list_timelines", { filter });
      if (answer.type !== "logs.timelines") throw refusal(answer);
      return (
        (answer.body as { timelines?: RequestTimelineEntry[] }).timelines ?? []
      );
    },
    async listSummoning(filter) {
      const answer = await bridge.request("logs.list_summoning", { filter });
      if (answer.type !== "logs.summoning") throw refusal(answer);
      return (
        (answer.body as { decisions?: SummoningDecisionEntry[] }).decisions ??
        []
      );
    },
    async listSettingChanges(filter) {
      const answer = await bridge.request("logs.list_setting_changes", {
        filter,
      });
      if (answer.type !== "logs.setting_changes") throw refusal(answer);
      return (
        (answer.body as { changes?: SettingChangeLogEntry[] }).changes ?? []
      );
    },
    async undoSettingChange(settingChangeId) {
      const answer = await bridge.request("logs.undo_setting_change", {
        setting_change_id: settingChangeId,
      });
      if (answer.type !== "logs.setting_change_undone") throw refusal(answer);
    },
    async listAdminAccess(filter) {
      const answer = await bridge.request("logs.list_admin_access", {
        filter,
      });
      if (answer.type !== "logs.admin_access") throw refusal(answer);
      return (answer.body as { entries?: AdminAccessEntry[] }).entries ?? [];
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
export function createFakeLogsApi(now: number = Date.now()): LogsApi {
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
    },
    {
      request_timeline_id: 2,
      finished_at: now - 30 * HOUR,
      device: "d1",
      steps: [
        { step_kind: "speech_ended", at_ms: 0 },
        { step_kind: "reply_spoken", at_ms: 700 },
      ],
    },
  ];
  const decisions: SummoningDecisionEntry[] = [
    {
      decision_id: 1,
      decided_at: now - 2 * HOUR,
      device: "d1",
      person: "p1",
      from_state: "idle",
      to_state: "listening",
      reason_code: "wake_word",
      reason_text: "The wake word was heard.",
    },
    {
      decision_id: 2,
      decided_at: now - 3 * HOUR,
      device: "d2",
      from_state: "idle",
      to_state: "idle",
      reason_code: "too_quiet",
      reason_text: "The sound was too quiet to count.",
    },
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
  ];
  // Like the server: person, device and time apply to every list.
  const narrow = <T>(
    rows: T[],
    filter: LogFilter,
    row: {
      at: (one: T) => number;
      people: (one: T) => (string | undefined)[];
      device: (one: T) => string | undefined;
    },
  ) =>
    rows.filter(
      (one) =>
        (!filter.person || row.people(one).includes(filter.person)) &&
        (!filter.device || row.device(one) === filter.device) &&
        (filter.since === undefined || row.at(one) >= filter.since) &&
        (filter.until === undefined || row.at(one) <= filter.until),
    );
  return {
    async listTimelines(filter) {
      return narrow(timelines, filter, {
        at: (one) => one.finished_at,
        people: (one) => [one.person],
        device: (one) => one.device,
      });
    },
    async listSummoning(filter) {
      return narrow(decisions, filter, {
        at: (one) => one.decided_at,
        people: (one) => [one.person],
        device: (one) => one.device,
      });
    },
    async listSettingChanges(filter) {
      return narrow(changes, filter, {
        at: (one) => one.changed_at,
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
    async listAdminAccess(filter) {
      return narrow(access, filter, {
        at: (one) => one.accessed_at,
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
