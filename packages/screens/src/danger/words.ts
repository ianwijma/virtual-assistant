// Every word of the section "Dangerous actions".

import type { DeviceForm } from "@heem/bridge";

export const sectionWords = {
  heading: "Dangerous actions",
  sentence: "These cannot be undone.",
};

export const actionWords = {
  reset: {
    title: "Reset this app",
    summary: "Erases its settings and sets it up again.",
    word: "Reset",
    consequence:
      "This app forgets who you are, its settings and everything it keeps on this device. Changes still waiting to be sent are lost. It restarts and asks to be set up again. If home cannot be reached, an admin removes the device from the list.",
    workingLine: "Resetting this app. This takes a moment.",
  },
  sign_out: {
    title: "Sign out",
    summary: "Removes you from this device.",
    word: "Sign out",
    consequence:
      "This device is removed from your household and forgets everything of yours. Changes still waiting to be sent are lost. It restarts and asks you to sign in again.",
    workingLine: "Signing out. This takes a moment.",
  },
};

/** What each form of device is called in the texts (decision 2185). */
export const deviceWords: Record<DeviceForm, string> = {
  phone: "phone",
  tablet: "tablet",
  desktop: "computer",
  web_app: "web app",
  admin_panel: "admin panel",
};

/** The summary of "Sign out" on a household device. */
export const signOutSummaryOnHousehold = (form: DeviceForm) =>
  `Removes this ${deviceWords[form]} from the household.`;

/** A reset that waits for home's answer. */
export const resetWaitingWords = (device: string) =>
  `Home has not answered yet. This ${device} resets when it does.`;

/**
 * What a web app says in place of `could_not_restart`: it clears the browser
 * itself, before it loads anew.
 */
export const couldNotClearBrowserWords =
  "This browser did not clear it. Close other tabs with Heem, then try again.";

/** The second line of an action that waits for home to be reached. */
export const needsHomeSummary = "Needs home";

export const failureWords = {
  home_unreachable: "Home cannot be reached. Nothing was cleared.",
  no_answer: "Home has not answered yet. This app signs out when it does.",
  // Only a household device asks home before it resets. `DangerSettings`
  // names the form it runs on.
  no_answer_reset: resetWaitingWords("device"),
  confirmation_needed: "An admin has to confirm again. Nothing was cleared.",
  could_not_begin: "This app could not be cleared. Try again.",
  could_not_restart: "The app could not restart. Close it and open it again.",
};
