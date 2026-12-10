import type { DeviceForm } from "@heem/bridge";

/** The shorter side of the screen, in CSS pixels, from which a mobile device is a tablet. */
const TABLET_FROM = 600;

/**
 * What this device says it is at sign-in: a phone, a tablet or a desktop.
 *
 * Decided (decision 1329, docs/design/technical/clients/mobile.md): this
 * browser fallback tells a phone or tablet by the user agent, and between the
 * two by the shorter side of the screen. The desktop build and the web admin
 * say desktop.
 */
export function deviceForm(): DeviceForm {
  if (!/Android|iPhone|iPad/.test(navigator.userAgent)) return "desktop";
  return Math.min(screen.width, screen.height) < TABLET_FROM
    ? "phone"
    : "tablet";
}
