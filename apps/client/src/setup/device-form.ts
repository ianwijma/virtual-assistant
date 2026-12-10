import type { DeviceForm } from "@heem/bridge";

/** The shorter side of the screen, in CSS pixels, from which a mobile device is a tablet. */
const TABLET_FROM = 600;

/**
 * What this device says it is at sign-in: a phone, a tablet or a desktop.
 *
 * Suggested rule, pending the owner (see "How does the app decide its form at
 * sign-in?" in docs/open-questions.md): a phone or tablet is told by the user
 * agent, and between the two by the shorter side of the screen.
 */
export function deviceForm(): DeviceForm {
  if (!/Android|iPhone|iPad/.test(navigator.userAgent)) return "desktop";
  return Math.min(screen.width, screen.height) < TABLET_FROM
    ? "phone"
    : "tablet";
}
