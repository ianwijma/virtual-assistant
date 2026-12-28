import {
  Desktop,
  GearSix,
  type Icon,
  IdentificationCard,
  Question,
  Robot,
  UserCircle,
} from "@heem/assets/icons";
import type { Role } from "@heem/bridge";

/** A place in the side bar. */
export type Destination = { name: string; icon: Icon; summary: string };

/** A member's own page, in place of People. */
export const PROFILE = "Profile";
/** A member's own settings: the person scope. */
export const OWN_SETTINGS = "Settings";

/** What the assistants know about the person who is signed in, for every role. */
export const ABOUT_YOU_DESTINATION: Destination = {
  name: "About you",
  icon: IdentificationCard,
  summary: "What assistants know about you.",
};

/** Questions about Heem itself, for every role. */
export const HELP_DESTINATION: Destination = {
  name: "Help",
  icon: Question,
  summary: "How Heem works.",
};

/**
 * What a member reaches. People, AI providers, Speech, Feedback and the logs
 * are left out: the server refuses them to a member. Assistants and Devices
 * use the admin's pages (the frame matches them by name); the server leaves
 * out what is not the member's own.
 */
export const MEMBER_DESTINATIONS: Destination[] = [
  { name: PROFILE, icon: UserCircle, summary: "Your own page." },
  ABOUT_YOU_DESTINATION,
  { name: "Assistants", icon: Robot, summary: "The assistants you made." },
  { name: "Devices", icon: Desktop, summary: "The devices signed in." },
  // No feature pages (Timers, Lists, Notifications) for a member for now (decision 1539).
  { name: OWN_SETTINGS, icon: GearSix, summary: "Your own settings." },
  HELP_DESTINATION,
];

/**
 * The side bar for a role: an admin keeps the admin's destinations, a member
 * gets only their own. The role comes from the server; the server still
 * judges every request.
 */
export function destinationsFor(
  role: Role,
  adminDestinations: Destination[],
): Destination[] {
  return role === "admin" ? adminDestinations : MEMBER_DESTINATIONS;
}

/** Where a role lands after sign-in: an admin on People, a member on their own page. */
export function landingFor(role: Role): string {
  return role === "admin" ? "People" : PROFILE;
}
