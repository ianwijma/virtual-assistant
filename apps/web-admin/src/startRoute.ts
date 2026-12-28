import type { Role } from "@heem/bridge";
import { type Place, placeAt } from "./address";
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
  /** The path of the browser's address, such as `/devices/<device id>`. */
  address?: string;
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
   * not; a signed-in admin without `setup.needed` means it does.
   */
  defaultAssistantExists: boolean;
};

/**
 * The screen to show. `panel` is the frame, at the place that was asked for or
 * else on the landing page; `no_person` is a sign-in that is not a person's,
 * such as a household device.
 */
export type Route =
  | { screen: "welcome" }
  | { screen: "setup"; step: number }
  | { screen: "signin" }
  | { screen: "no_person" }
  | { screen: "panel"; place?: Place };

/**
 * The one place that decides where the admin panel starts.
 *
 * - Not signed in, set-up offered: the mail or email step the location names,
 *   else the welcome. With a saved mail account the email step comes first.
 * - Not signed in, no set-up offered: the sign-in form.
 * - Signed in without a person or a role (a household device): `no_person`.
 * - Signed in member: the panel, also while the set-up is offered; only an
 *   admin continues the set-up.
 * - Signed in admin, set-up unfinished: the household step or a later stored
 *   one, never past the AI provider while no default assistant exists.
 * - Signed in admin, set-up done: the Speech step when it is stored, else the
 *   panel.
 *
 * The panel opens at the place in the address, else at the stored one. The
 * frame leaves out a place that the person cannot reach.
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
  const stored = step === undefined ? placeAt(input.location ?? "") : undefined;
  const place = placeAt(input.address ?? "") ?? stored;
  const panel: Route = place ? { screen: "panel", place } : { screen: "panel" };
  if (input.role === "member") return panel;
  if (input.setupNeeded || !input.defaultAssistantExists) {
    const later = Math.max(HOUSEHOLD_STEP, step ?? HOUSEHOLD_STEP);
    return { screen: "setup", step: Math.min(later, AI_PROVIDER_STEP) };
  }
  if (step === SPEECH_STEP) return { screen: "setup", step: SPEECH_STEP };
  return panel;
}
