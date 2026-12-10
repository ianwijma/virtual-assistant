import type {
  AdminRefused,
  Bridge,
  Envelope,
  PermissionDenied,
  PersonFound,
  PersonRecord,
  SettingsValues,
  SettingsWritten,
  SettingValue,
} from "@heem/bridge";

/** The calls of a member's own pages, without React. */

/** One line for each reason the server refuses an admin action. */
const REFUSED_LINES: Partial<Record<AdminRefused["reason"], string>> = {
  not_found: "The server did not find this.",
  invalid_value: "The server did not accept this value.",
  service_failed: "The server could not do this. Try again.",
};

/**
 * The line to show when the server refuses a request, or `undefined` when the
 * answer is not a refusal. The server is the judge; the panel only says so.
 */
export function refusalLine(answer: Envelope): string | undefined {
  if (answer.type === "permission.denied") {
    const { reason } = (answer.body ?? {}) as Partial<PermissionDenied>;
    return `The server refused this${reason ? `: ${reason}` : "."}`;
  }
  if (answer.type === "admin.refused") {
    const { reason, detail } = (answer.body ?? {}) as Partial<AdminRefused>;
    return (
      (reason && REFUSED_LINES[reason]) ??
      `The server refused this${detail ? `: ${detail}` : "."}`
    );
  }
  return undefined;
}

/** Throws the refusal line when the answer is not of the expected type. */
function expect(answer: Envelope, type: string) {
  if (answer.type === type) return;
  throw new Error(refusalLine(answer) ?? "The server gave no answer to this.");
}

/** The signed-in person's own record, with `people.get` on themselves. */
export async function getOwnPerson(
  bridge: Bridge,
  person: string,
): Promise<PersonRecord> {
  const answer = await bridge.request("people.get", { person });
  expect(answer, "people.record");
  return (answer.body as PersonFound).person;
}

/** The person's own settings: every key the server keeps at the person scope. */
export async function readOwnSettings(
  bridge: Bridge,
  person: string,
): Promise<SettingValue[]> {
  const answer = await bridge.request("settings.read", {
    owner: { type: "person", person },
  });
  expect(answer, "settings.values");
  return (answer.body as SettingsValues).values;
}

/** Saves own settings. Rejects with one line when the server refuses a key. */
export async function writeOwnSettings(
  bridge: Bridge,
  person: string,
  values: SettingValue[],
): Promise<void> {
  const answer = await bridge.request("settings.write", {
    owner: { type: "person", person },
    values,
  });
  expect(answer, "settings.written");
  const { denied } = answer.body as SettingsWritten;
  if (denied.length > 0) {
    throw new Error(`The server did not save: ${denied.join(", ")}.`);
  }
}

/** A name to show: the server keeps no name yet, so the email's local part stands in. */
export function nameOf(record: Pick<PersonRecord, "email">): string {
  return record.email.split("@")[0] || record.email;
}
