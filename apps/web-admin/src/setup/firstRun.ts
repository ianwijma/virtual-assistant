import type {
  Bridge,
  MailSecurity,
  Role,
  SetupNeeded,
  SetupRefusedReason,
} from "@heem/bridge";
import { askWithLimit } from "@heem/screens/waits";
import type { Place } from "../address";
import { nameOf } from "../pages/member/memberCalls";
import type { AssistantInterface, MadeAssistant } from "./assistants";

/** The calls of the first-run set-up, without React. */

/** Resolves when the server says the set-up is needed. */
export function waitForSetupNeeded(bridge: Bridge): Promise<SetupNeeded> {
  return new Promise((resolve) => {
    // A message that came before the listener is handed over inside `on`,
    // before it returns, so the stop function may not be there yet.
    let arrived = false;
    let stop: (() => void) | undefined;
    stop = bridge.on("setup.needed", (body) => {
      arrived = true;
      stop?.();
      resolve(body);
    });
    if (arrived) stop();
  });
}

export type MailAccount = {
  host: string;
  port: number;
  security: MailSecurity;
  username: string;
  password: string;
  fromAddress: string;
};

/** Saves the mail account. Rejects with one line about why the server refused it. */
export async function saveMailAccount(bridge: Bridge, account: MailAccount) {
  const answer = await bridge.request("setup.mail_account", {
    host: account.host,
    port: account.port,
    security: account.security,
    username: account.username,
    password: account.password,
    from_address: account.fromAddress,
  });
  if (answer.type !== "setup.refused") return;
  const body = answer.body as { reason: string; detail?: string };
  throw new Error(
    body.reason === "already_set_up"
      ? "The mail account is already set up."
      : `The mail server did not accept this${body.detail ? `: ${body.detail}` : "."}`,
  );
}

/** Asks the server to mail a code to the first admin. */
export async function requestCode(bridge: Bridge, email: string) {
  const answer = await bridge.request("signin.email", { email });
  if (answer.type === "setup.refused") {
    const { detail } = answer.body as { reason: string; detail?: string };
    throw new Error(
      `The code could not be mailed${detail ? `: ${detail}` : "."}`,
    );
  }
  if (answer.type === "signin.refused") {
    const { reason } = answer.body as { reason?: string };
    throw new Error(
      reason === "too_many_tries"
        ? "Too many codes were asked for. Try again later."
        : "That email was refused.",
    );
  }
}

// One line for each reason the server refuses a code.
const REFUSED_LINES: Record<string, string> = {
  wrong: "That code is wrong.",
  expired: "That code has run out.",
  too_many_tries:
    "Too many wrong tries. Wait 10 minutes, then ask for a new code.",
  not_approved: "This sign-in is not approved.",
};

/** Hands over the code. Rejects with one line about why it was refused. */
export async function confirmCode(bridge: Bridge, email: string, code: string) {
  const answer = await bridge.request("signin.code", { email, code });
  if (answer.type === "signin.accepted") return;
  const { reason } = (answer.body ?? {}) as { reason?: string };
  throw new Error(REFUSED_LINES[reason ?? ""] ?? "That code was refused.");
}

/** Redeems the one-time link of the desktop or the phone. Rejects with one line when refused. */
export async function redeemAdminLink(bridge: Bridge, linkToken: string) {
  const answer = await bridge.request("signin.link", { link_token: linkToken });
  if (answer.type === "signin.accepted") return;
  throw new Error(
    "This admin link has run out or was used already. Sign in with your email.",
  );
}

/** A simple name for this browser, from its user agent. */
export function browserName(userAgent: string): string {
  if (/Edg\//.test(userAgent)) return "Edge";
  if (/Firefox\//.test(userAgent)) return "Firefox";
  if (/Chrome\/|Chromium\//.test(userAgent)) return "Chrome";
  if (/Safari\//.test(userAgent)) return "Safari";
  return "Browser";
}

/** Where the browser keeps its key. A sign-out leaves it. */
const BROWSER_KEY = "heem-admin-browser-key";

/**
 * The random key that keeps this browser the same device, made once. It is no
 * sign-in, and is never logged. None without lasting storage.
 */
function browserKey(): string | undefined {
  try {
    const kept = localStorage.getItem(BROWSER_KEY);
    if (kept && kept.length >= 32) return kept;
    const made = Array.from(
      crypto.getRandomValues(new Uint8Array(32)),
      (byte) => byte.toString(16).padStart(2, "0"),
    ).join("");
    localStorage.setItem(BROWSER_KEY, made);
    return made;
  } catch {
    return undefined;
  }
}

/**
 * Registers this browser as the admin's personal device, after the code was
 * accepted. Gives the id of the device. Rejects when it is not granted.
 */
export async function registerBrowser(
  bridge: Bridge,
  userAgent: string,
): Promise<string> {
  const answer = await bridge.request("signin.register", {
    kind: "personal",
    form: "admin_panel",
    name: browserName(userAgent),
    capabilities: { screen: true, text_input: true, admin_panel: true },
    browser_key: browserKey(),
  });
  if (answer.type !== "signin.granted") {
    throw new Error("This browser could not be signed in.");
  }
  return (answer.body as { device: string }).device;
}

/** The names of the set-up steps, in order, as the page location uses them. */
export const SETUP_STEP_NAMES = [
  "welcome",
  "mail_account",
  "email",
  "household",
  "ai_provider",
  "speech",
];

/** The step a page location names, if it is a set-up step. */
export function setupStepOf(location: string): number | undefined {
  if (!location.startsWith("setup/")) return undefined;
  const index = SETUP_STEP_NAMES.indexOf(location.slice("setup/".length));
  return index < 0 ? undefined : index;
}

/** What the panel needs to open the frame. */
export type Opened = {
  householdName: string;
  /** This browser's own device; absent on the mock. */
  device?: string;
  /** The place to open at, from the address. None: the landing page. */
  place?: Place;
  /** The signed-in person and their role, from the welcome or the grant. */
  person?: string;
  role?: Role;
  /** What the set-up learned; only right after the set-up. */
  household?: Household;
};

/** Tells the core where the page is, so a reload can come back to it. */
export function keepPageLocation(bridge: Bridge, location: string) {
  bridge.send("session.page_location", { location });
}

export const SIGN_OUT_FAILED = "Sign-out did not work. Try again.";

const SIGN_OUT_WAIT_MS = 10_000;

/**
 * Signs this browser out: the server ends its sign-in (`devices.done`), then
 * the core forgets it and says so. A person's device stays in the list; the
 * server allows that for no other, so a household sign-in passes
 * `keepsDevice: false` and is removed. Rejects with one line when the
 * connection is lost or nothing answers in time; nothing is cleared then. The
 * caller reloads the page afterwards.
 */
export async function signOut(
  bridge: Bridge,
  device: string,
  { waitMs = SIGN_OUT_WAIT_MS, keepsDevice = true } = {},
): Promise<void> {
  const failure = new Error(SIGN_OUT_FAILED);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stop: (() => void) | undefined;
  const lost = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(failure), waitMs);
    // A message kept from before is handed over inside `on`: not a new loss.
    let armed = false;
    stop = bridge.on("session.connect_failed", () => {
      if (armed) reject(failure);
    });
    armed = true;
  });
  lost.catch(() => {});
  const revoke = askWithLimit(() =>
    bridge.request("devices.revoke", { device, keeps_device: keepsDevice }),
  );
  try {
    const answer = await Promise.race([revoke.answer, lost]);
    if (answer.type !== "devices.done") throw failure;
    // The server closes this connection once the device is gone: that is not
    // a failure any more, only the time limit still counts.
    stop?.();
    await Promise.race([bridge.request("session.forget_sign_in", {}), lost]);
  } catch {
    throw failure;
  } finally {
    revoke.giveUp();
    clearTimeout(timer);
    stop?.();
  }
}

/** The notice a page keeps over one reload, for the sign-in form to show. */
const NOTICE_KEY = "heem-admin-notice";

export function keepNotice(text: string) {
  try {
    sessionStorage.setItem(NOTICE_KEY, text);
  } catch {
    // Without storage the notice is lost; the sign-in still works.
  }
}

export function takeNotice(): string | undefined {
  try {
    const text = sessionStorage.getItem(NOTICE_KEY) ?? undefined;
    sessionStorage.removeItem(NOTICE_KEY);
    return text;
  } catch {
    return undefined;
  }
}

/**
 * The people of the household, from the server. Rejects when the server
 * denies the list: only an admin may see it.
 */
export async function listPeopleOnServer(bridge: Bridge): Promise<Person[]> {
  const answer = await bridge.request("people.list", {});
  if (answer.type !== "people.listed") {
    throw new Error("The server did not list the people.");
  }
  const body = answer.body as {
    people?: { person: string; email: string; name?: string; role: string }[];
  };
  return (body.people ?? []).map((one) => ({
    id: one.person,
    name: nameOf(one),
    savedName: one.name,
    email: one.email,
    role: one.role === "admin" ? "Admin" : "Member",
  }));
}

/**
 * Listens for `signin.granted` from now on, for the person and role of a
 * fresh sign-in: the welcome came before it and carries neither. And for the
 * `setup.needed` that follows it when an admin's set-up is not finished.
 */
export function trackGrant(bridge: Bridge) {
  let granted: { person?: string; role?: Role } = {};
  let needed: SetupNeeded | undefined;
  bridge.on("signin.granted", (body) => {
    granted = { person: body.person, role: body.role };
    // One from before the sign-in was for a browser that was not signed in.
    needed = undefined;
  });
  bridge.on("setup.needed", (body) => {
    needed = body;
  });
  return {
    granted: () => granted,
    /**
     * The last `setup.needed`. One that came before the first screen was drawn
     * is only here: this listener took it from the bridge.
     */
    lastNeeded: () => needed,
    /** Asks once around: what the server sent after the grant has come then. */
    async setupNeeded() {
      await bridge.request("health.ping", {});
      return needed;
    },
  };
}

/** What the time zone's field says when the server refused it. */
export const TIME_ZONE_NOT_KNOWN =
  "The server does not know this time zone. Choose another one.";

/** Why the server refused the household step, for the pane to show. */
export type HouseholdRefusal = Extract<
  SetupRefusedReason,
  | "time_zone_not_known"
  | "household_address_not_valid"
  | "household_address_fixed"
  | "household_address_elsewhere"
>;

/**
 * Saves the household's name, time zone and address, with the language chosen
 * on the welcome as the household's interface language. `confirmed`: the
 * admin goes on with an address that does not lead to this server. Gives the
 * reason when the step is refused; nothing is saved then.
 */
export async function saveHousehold(
  bridge: Bridge,
  household: {
    name: string;
    language: string;
    timeZone: string;
    address: string;
    confirmed?: boolean;
  },
): Promise<HouseholdRefusal | undefined> {
  const answer = await bridge.request("setup.household", {
    household_name: household.name,
    interface_language: household.language,
    time_zone: household.timeZone,
    household_address: household.address,
    ...(household.confirmed ? { household_address_confirmed: true } : {}),
  });
  if (answer.type !== "setup.refused") return undefined;
  const { reason } = answer.body as { reason: SetupRefusedReason };
  switch (reason) {
    case "time_zone_not_known":
    case "household_address_not_valid":
    case "household_address_fixed":
    case "household_address_elsewhere":
      return reason;
    default:
      throw new Error("The household is already set up.");
  }
}

/** What the set-up learned, for the admin panel to show. */
export type Household = {
  householdName: string;
  adminEmail: string;
  language: string;
  assistant: MadeAssistant;
};

/**
 * Saves the AI provider. The server makes the default assistant when it saves
 * it, so the mock makes it here, through the assistant interface.
 */
export async function saveAiProvider(
  assistants: AssistantInterface,
  learned: Omit<Household, "assistant"> & {
    providerName: string;
    modelName: string;
    assistantName: string;
  },
): Promise<Household> {
  const assistant = await assistants.makeDefaultAssistant({
    assistantName: learned.assistantName,
    language: learned.language,
    providerName: learned.providerName,
    modelName: learned.modelName,
  });
  return {
    householdName: learned.householdName,
    adminEmail: learned.adminEmail,
    language: learned.language,
    assistant,
  };
}

// One line for each reason the server refuses the AI provider.
const PROVIDER_REFUSED_LINES: Record<string, string> = {
  provider_not_supported:
    "The server cannot use this provider yet. Choose OpenRouter.",
  admin_not_signed_in: "Confirm your email first.",
  api_key_missing: "Enter the API key.",
  vault_failed: "The server could not save the key. Try again.",
  assistant_name_not_valid: "Give the assistant a name you can say.",
  household_address_missing:
    "Choose the address of your home first, in the step before this one.",
};

/** The server stores another household address than this window saw. */
export class HouseholdAddressChanged extends Error {
  /** `stored`: the address the server has now. Named, since Continue takes it. */
  constructor(readonly stored: string) {
    super(
      `The address of your home was changed to ${stored} in another window. Go back if that is not right.`,
    );
  }
}

/**
 * Saves the AI provider on the real server with `setup.ai_provider`, with the
 * household address this window saw. The server makes the default assistant.
 * Rejects with one line when it refuses.
 */
export async function saveAiProviderOnServer(
  bridge: Bridge,
  learned: Parameters<typeof saveAiProvider>[1],
  householdAddress: string,
  apiKey: string,
): Promise<Household> {
  const answer = await bridge.request("setup.ai_provider", {
    assistant_name: learned.assistantName,
    language: learned.language,
    provider_name: learned.providerName,
    model_name: learned.modelName,
    api_key: apiKey,
    household_address: householdAddress,
  });
  if (answer.type === "setup.refused") {
    const { reason, detail } = answer.body as {
      reason: string;
      detail?: string;
    };
    // The server always names the stored address here.
    if (reason === "household_address_changed" && detail) {
      throw new HouseholdAddressChanged(detail);
    }
    throw new Error(
      PROVIDER_REFUSED_LINES[reason] ??
        `The AI provider was not accepted${detail ? `: ${detail}` : "."}`,
    );
  }
  return {
    householdName: learned.householdName,
    adminEmail: learned.adminEmail,
    language: learned.language,
    assistant: {
      assistantName: learned.assistantName,
      language: learned.language,
      providerName: learned.providerName,
      modelName: learned.modelName,
      figure: "butterfly",
      servesGuests: true,
      everyModule: true,
      everyDevice: true,
    },
  };
}

// The speech the assistant starts with (decision 722); the pane has no pickers.
export const SPEECH_ENGINE_PROVIDER = "local";
export const SPEECH_VOICE = "en_US-ljspeech-medium";

/**
 * Saves the speech step with `setup.speech`: the fixed provider and voice, in
 * the language chosen on the welcome step. Rejects with one line when the
 * server refuses it.
 */
export async function saveSpeech(bridge: Bridge, language: string) {
  const answer = await bridge.request("setup.speech", {
    speech_to_text_provider: SPEECH_ENGINE_PROVIDER,
    text_to_speech_provider: SPEECH_ENGINE_PROVIDER,
    language,
    voice: SPEECH_VOICE,
  });
  if (answer.type === "setup.refused") {
    throw new Error("The server did not save the speech settings.");
  }
}

/** A person on the people page. */
export type Person = {
  /** The server's id of the person; absent on the mock. */
  id?: string;
  /** The name to show: with none set, the email's local part stands in. */
  name: string;
  /** The name that is set, if any. */
  savedName?: string;
  email: string;
  role: "Admin" | "Member";
  /** Only known right after the set-up; the server does not list it. */
  assistantName?: string;
};

/** The people of the household. After the set-up that is the first admin. */
export function peopleOf(household: Household): Person[] {
  return [
    {
      // No name is asked yet: the email's local part stands in.
      name: household.adminEmail.split("@")[0] ?? household.adminEmail,
      email: household.adminEmail,
      role: "Admin",
      assistantName: household.assistant.assistantName,
    },
  ];
}
