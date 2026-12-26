import type { Role } from "@heem/bridge";
import { setupStepOf } from "./setup/firstRun";

/** The set-up steps by number, as the page location names them. */
const MAIL_STEP = 1;
const EMAIL_STEP = 2;
const HOUSEHOLD_STEP = 3;
const AI_PROVIDER_STEP = 4;
const SPEECH_STEP = 5;

/** What decides the first screen: the same at start-up, after a sign-in and after a reload. */
export type StartInput = {
  /** The text of the stored `session.page_location`, if any. */
  location?: string;
  /** The welcome carried a device. */
  signedIn: boolean;
  /** The role the welcome or the sign-in grant carried. */
  role?: Role;
  /** The person the welcome or the grant carried; absent on a household device. */
  person?: string;
  /** The server says the set-up is not finished. */
  setupNeeded: boolean;
  mailAccountSet: boolean;
  /**
   * The default assistant exists. Signed in with `setup.needed` means it does
   * not; a signed-in admin without `setup.needed` means it does; after a
   * sign-in the list of `assistants.assigned` tells.
   */
  defaultAssistantExists: boolean;
};

/**
 * The place to start at: the page an app's link asks for (`?page=`), else the
 * stored one. Only a features page can be asked for, and a set-up that is not
 * finished goes first.
 */
export function startLocation(
  search: string,
  stored: string | undefined,
): string | undefined {
  const asked = new URLSearchParams(search).get("page");
  return asked?.startsWith("features/") && !stored?.startsWith("setup/")
    ? asked
    : stored;
}

/**
 * The screen to show. `member` is the frame on the member's own page;
 * `no_person` is a sign-in that is not a person's, such as a household device.
 */
export type Route =
  | { screen: "welcome" }
  | { screen: "setup"; step: number }
  | { screen: "signin" }
  | { screen: "member" }
  | { screen: "no_person" }
  | { screen: "people" }
  | { screen: "person"; id: string }
  | { screen: "feature"; name: string };

/**
 * The one place that decides where the admin panel starts.
 *
 * - Not signed in, set-up offered: the mail or email step the location names,
 *   else the welcome. With a saved mail account the email step comes first.
 * - Not signed in, no set-up offered: the sign-in form.
 * - Signed in without a person or a role (a household device): `no_person`.
 * - Signed in member: the member's own page in the frame, also while the
 *   set-up is offered; only an admin continues the set-up.
 * - Signed in admin, set-up unfinished: the household step or a later stored
 *   one, never past the AI provider while no default assistant exists.
 * - Signed in admin, set-up done: the Speech step when it is stored, else
 *   People or the stored person.
 */
export function startRoute(input: StartInput): Route {
  const step =
    input.location === undefined ? undefined : setupStepOf(input.location);
  if (!input.signedIn) {
    if (!input.setupNeeded) return { screen: "signin" };
    if (step === MAIL_STEP) return { screen: "setup", step: MAIL_STEP };
    if (step === EMAIL_STEP) {
      return {
        screen: "setup",
        step: input.mailAccountSet ? EMAIL_STEP : MAIL_STEP,
      };
    }
    return { screen: "welcome" };
  }
  if (input.person === undefined || input.role === undefined) {
    return { screen: "no_person" };
  }
  if (input.role === "member") return { screen: "member" };
  if (input.setupNeeded || !input.defaultAssistantExists) {
    const later = Math.max(HOUSEHOLD_STEP, step ?? HOUSEHOLD_STEP);
    return { screen: "setup", step: Math.min(later, AI_PROVIDER_STEP) };
  }
  if (step === SPEECH_STEP) return { screen: "setup", step: SPEECH_STEP };
  const location = input.location ?? "";
  if (location.startsWith("people/") && location.length > "people/".length) {
    return { screen: "person", id: location.slice("people/".length) };
  }
  if (
    location.startsWith("features/") &&
    location.length > "features/".length
  ) {
    return { screen: "feature", name: location.slice("features/".length) };
  }
  return { screen: "people" };
}
