import {
  Bell,
  Desktop,
  GearSix,
  type Icon,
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

/**
 * What a member reaches. People, AI providers, Speech, Feedback and the logs
 * are left out: the server refuses them to a member. Assistants, Devices and
 * Notifications use the admin's pages (the frame matches them by name); the
 * server leaves out what is not the member's own.
 */
export const MEMBER_DESTINATIONS: Destination[] = [
  { name: PROFILE, icon: UserCircle, summary: "Your own page." },
  { name: "Assistants", icon: Robot, summary: "The assistants you made." },
  { name: "Devices", icon: Desktop, summary: "The devices signed in." },
  {
    name: "Notifications",
    icon: Bell,
    summary: "Where each person's notifications go.",
  },
  { name: OWN_SETTINGS, icon: GearSix, summary: "Your own settings." },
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
