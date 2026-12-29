import type {
  AdminRefused,
  Bridge,
  Envelope,
  PermissionDenied,
  PersonChanged,
  PersonFound,
  PersonRecord,
  SettingsValues,
  SettingsWritten,
  SettingValue,
} from "@heem/bridge";
import { askWithLimit } from "@heem/screens/waits";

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

/** The person's own settings: every key the server keeps at the person scope, or only `keys`. */
export async function readOwnSettings(
  bridge: Bridge,
  person: string,
  keys?: string[],
): Promise<SettingValue[]> {
  const answer = await bridge.request("settings.read", {
    owner: { type: "person", person },
    ...(keys ? { setting_keys: keys } : {}),
  });
  expect(answer, "settings.values");
  return (answer.body as SettingsValues).values;
}

/**
 * Saves own settings. Gives the keys the server did not save; the rest were
 * written. Rejects with one line when the whole write is refused or no answer
 * comes, for example when the connection drops.
 */
export async function writeOwnSettings(
  bridge: Bridge,
  person: string,
  values: SettingValue[],
): Promise<string[]> {
  const answer = await answerInTime(bridge, () =>
    bridge.request("settings.write", {
      owner: { type: "person", person },
      values,
    }),
  );
  expect(answer, "settings.written");
  return (answer.body as SettingsWritten).denied;
}

export const NO_ANSWER = "The server did not answer. Try again.";
const ANSWER_WAIT_MS = 10_000;

/** The answer, or a rejection with `NO_ANSWER` when the connection is lost or time runs out. */
async function answerInTime(
  bridge: Bridge,
  ask: () => Promise<Envelope>,
  waitMs = ANSWER_WAIT_MS,
): Promise<Envelope> {
  const { answer, giveUp } = askWithLimit(ask);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stop: (() => void) | undefined;
  const lost = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(NO_ANSWER)), waitMs);
    // A message kept from before is handed over inside `on`: not a new loss.
    let armed = false;
    stop = bridge.on("session.connect_failed", () => {
      if (armed) reject(new Error(NO_ANSWER));
    });
    armed = true;
  });
  lost.catch(() => {});
  try {
    return await Promise.race([answer, lost]);
  } finally {
    giveUp();
    clearTimeout(timer);
    stop?.();
  }
}

/** A name to show: with none set, the email's local part stands in. */
export function nameOf(record: Pick<PersonRecord, "email" | "name">): string {
  return record.name || record.email.split("@")[0] || record.email;
}

/**
 * A person in a choice, where two may have the same name: the name that is set
 * and the email, or the email alone.
 */
export function nameAndEmail(
  person: Pick<PersonRecord, "email" | "name">,
): string {
  return person.name ? `${person.name} (${person.email})` : person.email;
}

/** Sets a person's name; a blank one clears it. Gives the person as they are now. */
export async function setPersonName(
  bridge: Bridge,
  person: string,
  name: string,
): Promise<PersonRecord> {
  const answer = await answerInTime(bridge, () =>
    bridge.request("people.set_name", { person, name }),
  );
  if (
    answer.type === "admin.refused" &&
    (answer.body as Partial<AdminRefused>).reason === "invalid_value"
  ) {
    throw new Error("A name has at most 80 characters, on one line.");
  }
  expect(answer, "people.changed");
  return (answer.body as PersonChanged).person;
}
