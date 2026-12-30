import type { EnrolmentApp } from "@heem/screens";
import type { AppPlatform } from "../platform/platform";

/** As which app this device draws the screens for recording a voice. */
export function enrolmentAppOf(
  platform: Pick<AppPlatform, "isPhoneApp" | "registrationForm">,
): EnrolmentApp {
  if (platform.isPhoneApp) return "phone";
  return platform.registrationForm() === "web_app" ? "browser" : "desktop";
}
