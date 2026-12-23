import type {
  AssistantsListed,
  Bridge,
  Envelope,
  PersonRecord,
  Role,
} from "@heem/bridge";
import type { LightAndDarkColour } from "@heem/ui";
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
  /** The person's own accent, or undefined when none is set. */
  readAccent(person: string): Promise<StoredAccent | undefined>;
  /** The household's accent, or undefined when none is set. */
  readHouseholdAccent(): Promise<StoredAccent | undefined>;
  /** Saves the person's own accent; undefined removes it, so they follow the household. */
  writeAccent(person: string, accent: StoredAccent | undefined): Promise<void>;
  /** The names of the assistants this person owns. */
  listOwnedAssistants(person: string): Promise<string[]>;
};

/** An accent as stored: a built-in name, or "own" with its two colours. */
export type StoredAccent = {
  name: string;
  colours?: { first: LightAndDarkColour; second: LightAndDarkColour };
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
export function refusal(answer: Envelope): Error {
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

/** The accent inside a stored `accent` value: its name and, for "own", its colours. */
function accentOf(value: unknown): StoredAccent | undefined {
  const stored = (value ?? {}) as {
    accent_name?: unknown;
    accent_own_first_light_colour?: unknown;
    accent_own_first_dark_colour?: unknown;
    accent_own_second_light_colour?: unknown;
    accent_own_second_dark_colour?: unknown;
  };
  if (typeof stored.accent_name !== "string") return undefined;
  const firstLight = stored.accent_own_first_light_colour;
  const firstDark = stored.accent_own_first_dark_colour;
  const secondLight = stored.accent_own_second_light_colour;
  const secondDark = stored.accent_own_second_dark_colour;
  return typeof firstLight === "string" &&
    typeof firstDark === "string" &&
    typeof secondLight === "string" &&
    typeof secondDark === "string"
    ? {
        name: stored.accent_name,
        colours: {
          first: {
            light: firstLight.toLowerCase(),
            dark: firstDark.toLowerCase(),
          },
          second: {
            light: secondLight.toLowerCase(),
            dark: secondDark.toLowerCase(),
          },
        },
      }
    : { name: stored.accent_name };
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
  const readAccentOf = async (
    owner: { type: "household" } | { type: "person"; person: string },
  ) => {
    const answer = await bridge.request("settings.read", {
      owner,
      setting_keys: ["accent"],
    });
    if (answer.type !== "settings.values") throw refusal(answer);
    const { values } = answer.body as {
      values: { setting_key: string; value: unknown }[];
    };
    const found = values.find((one) => one.setting_key === "accent");
    return found ? accentOf(found.value) : undefined;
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
    readAccent: (person) => readAccentOf({ type: "person", person }),
    readHouseholdAccent: () => readAccentOf({ type: "household" }),
    async writeAccent(person, accent) {
      const answer = await bridge.request("settings.write", {
        owner: { type: "person", person },
        values: [
          {
            setting_key: "accent",
            // `null` clears the setting at this scope: the person follows the household.
            value: accent
              ? {
                  accent_name: accent.name,
                  ...(accent.colours
                    ? {
                        accent_own_first_light_colour:
                          accent.colours.first.light,
                        accent_own_first_dark_colour: accent.colours.first.dark,
                        accent_own_second_light_colour:
                          accent.colours.second.light,
                        accent_own_second_dark_colour:
                          accent.colours.second.dark,
                      }
                    : {}),
                }
              : null,
          },
        ],
      });
      if (answer.type !== "settings.written") throw refusal(answer);
      const { denied } = answer.body as { denied: string[] };
      if (denied.length > 0) {
        throw new Error("The server did not save the accent.");
      }
    },
    async listOwnedAssistants(person) {
      const answer = await bridge.request("assistants.list", {});
      if (answer.type !== "assistants.listed") throw refusal(answer);
      const { assistants } = answer.body as {
        assistants: AssistantsListed["assistants"];
      };
      return assistants
        .filter(
          (one) => one.owner.type === "person" && one.owner.person === person,
        )
        .map((one) => one.name);
    },
  };
}
