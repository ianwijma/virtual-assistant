import type { Bridge, Envelope, PersonRecord, Role } from "@heem/bridge";
import { nameOf } from "../member/memberCalls";

/** A person of the household, as the people list and the person page show them. */
export type PersonEntry = {
  id: string;
  /** The server keeps no name yet: the email's local part stands in. */
  name: string;
  email: string;
  role: Role;
  removed: boolean;
};

/** A person's page: the entry, with what only `people.get` tells. */
export type PersonDetail = PersonEntry & {
  hasPhoto: boolean;
  devices: string[];
};

/** A sign-in code for a person, and until when it works. */
export type IssuedCode = { code: string; validUntil: number };

export type PeopleApiOptions = {
  /**
   * The device credential, for the photo address. Provisional: the credential
   * only arrives in `signin.granted`, so the caller passes what it kept of it.
   */
  credential: () => string | undefined;
};

/** The calls of the People pages. */
export type PeopleApi = {
  listPeople(): Promise<PersonEntry[]>;
  listRemoved(): Promise<PersonEntry[]>;
  getPerson(person: string): Promise<PersonDetail>;
  setRole(person: string, role: Role): Promise<void>;
  remove(person: string): Promise<void>;
  restore(person: string): Promise<void>;
  /** Gives the id of the invited person. */
  invite(email: string, role: Role): Promise<string>;
  uploadPhoto(person: string, file: File): Promise<void>;
  /** An address for the photo, or undefined when the person has none. */
  photoUrl(person: string): Promise<string | undefined>;
  issueSignInCode(email: string): Promise<IssuedCode>;
  /** The person's own accent name, or undefined when none is set. */
  readAccent(person: string): Promise<string | undefined>;
};

/**
 * The device credential the core kept in the tab's storage (`heem.tab`, key
 * `sign_in`, a kept sign-in as JSON). Undefined when none is kept.
 */
export function keptCredential(): string | undefined {
  try {
    const tab = JSON.parse(sessionStorage.getItem("heem.tab") ?? "{}");
    const kept = JSON.parse(tab.sign_in ?? "{}");
    return typeof kept.credential === "string" ? kept.credential : undefined;
  } catch {
    return undefined;
  }
}

/** One line for a reply that is not the one asked for. */
function refusal(answer: Envelope): Error {
  if (answer.type === "permission.denied") {
    return new Error("Only an admin may use the People pages.");
  }
  const { reason, detail } = (answer.body ?? {}) as {
    reason?: string;
    detail?: string;
  };
  if (answer.type === "admin.refused") {
    return new Error(
      reason === "not_found"
        ? "The server did not find this person."
        : reason === "invalid_value"
          ? "The server did not accept this value."
          : `The server refused this${detail ? `: ${detail}` : "."}`,
    );
  }
  return new Error("The server did not answer as expected.");
}

function entryOf(record: {
  person: string;
  email: string;
  role: Role;
  removed?: boolean;
}): PersonEntry {
  return {
    id: record.person,
    name: nameOf(record),
    email: record.email,
    role: record.role,
    removed: record.removed ?? false,
  };
}

function detailOf(record: PersonRecord): PersonDetail {
  return {
    ...entryOf(record),
    hasPhoto: record.has_photo,
    devices: record.devices,
  };
}

/** The accent name inside a stored accent value, whatever its shape. */
// Provisional: the stored shape of `accent` is not documented; a string or { accent_name } is read.
function accentNameOf(value: unknown): string | undefined {
  if (typeof value === "string") return value;
  const name = (value as { accent_name?: unknown } | null)?.accent_name;
  return typeof name === "string" ? name : undefined;
}

/** The People calls on the real server. Each rejects with one line when refused. */
export function createPeopleApi(
  bridge: Bridge,
  options: PeopleApiOptions,
): PeopleApi {
  const authorization = (): HeadersInit => {
    const credential = options.credential();
    return credential ? { Authorization: `Bearer ${credential}` } : {};
  };
  const change = async (
    type: "people.set_role" | "people.remove" | "people.restore",
    body: { person: string; role?: Role },
  ) => {
    const answer = await bridge.request(type, body as never);
    if (answer.type !== "people.changed") throw refusal(answer);
  };
  return {
    async listPeople() {
      const answer = await bridge.request("people.list", {});
      if (answer.type !== "people.listed") throw refusal(answer);
      const { people } = answer.body as {
        people: { person: string; email: string; role: Role }[];
      };
      return people.map(entryOf);
    },
    async listRemoved() {
      const answer = await bridge.request("people.list_removed", {});
      if (answer.type !== "people.removed_list") throw refusal(answer);
      const { people } = answer.body as { people: PersonRecord[] };
      return people.map(entryOf);
    },
    async getPerson(person) {
      const answer = await bridge.request("people.get", { person });
      if (answer.type !== "people.record") throw refusal(answer);
      return detailOf((answer.body as { person: PersonRecord }).person);
    },
    setRole: (person, role) => change("people.set_role", { person, role }),
    remove: (person) => change("people.remove", { person }),
    restore: (person) => change("people.restore", { person }),
    async invite(email, role) {
      const answer = await bridge.request("people.invite", { email, role });
      if (answer.type !== "people.invited") throw refusal(answer);
      return (answer.body as { person: string }).person;
    },
    async uploadPhoto(person, file) {
      const response = await fetch(`/people/${person}/photo`, {
        method: "PUT",
        headers: { ...authorization(), "Content-Type": file.type },
        body: file,
      });
      if (!response.ok) {
        throw new Error(
          response.status === 413
            ? "The photo is too large: 2 MB at most."
            : "The server did not take the photo.",
        );
      }
    },
    async photoUrl(person) {
      const response = await fetch(`/people/${person}/photo`, {
        headers: authorization(),
      });
      if (!response.ok) return undefined;
      return URL.createObjectURL(await response.blob());
    },
    async issueSignInCode(email) {
      const answer = await bridge.request("signin.code_issue", { email });
      if (answer.type !== "signin.code_issued") throw refusal(answer);
      const body = answer.body as { code: string; valid_until: number };
      return { code: body.code, validUntil: body.valid_until };
    },
    async readAccent(person) {
      const answer = await bridge.request("settings.read", {
        owner: { type: "person", person },
        setting_keys: ["accent"],
      });
      if (answer.type !== "settings.values") throw refusal(answer);
      const { values } = answer.body as {
        values: { setting_key: string; value: unknown }[];
      };
      const found = values.find((one) => one.setting_key === "accent");
      return found ? accentNameOf(found.value) : undefined;
    },
  };
}
