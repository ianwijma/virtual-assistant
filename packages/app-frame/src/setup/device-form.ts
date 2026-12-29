import type { DeviceForm } from "@heem/bridge";
import { walkVariant } from "./useWalk";

/** The forms the installed app can have. */
export type InstalledForm = Exclude<DeviceForm, "web_app" | "admin_panel">;

/** The shorter side of the screen, in CSS pixels, from which a mobile device is a tablet. */
const TABLET_FROM = 600;

/**
 * What this device says it is at sign-in: a phone, a tablet or a desktop.
 *
 * Decided (decision 1329, docs/design/technical/clients/mobile.md): this
 * browser fallback tells a phone or tablet by the user agent, and between the
 * two by the shorter side of the screen. The desktop build says desktop.
 *
 * The developer walk `?walk=household` acts as a tablet, so that it ends on the
 * household tablet's own form on a desktop too.
 */
export function deviceForm(): InstalledForm {
  if (walkVariant === "household") return "tablet";
  // Safari on an iPad says that it is a Mac, and no Mac has a touch screen.
  if (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1)
    return "tablet";
  if (!/Android|iPhone|iPad/.test(navigator.userAgent)) return "desktop";
  return Math.min(screen.width, screen.height) < TABLET_FROM
    ? "phone"
    : "tablet";
}
