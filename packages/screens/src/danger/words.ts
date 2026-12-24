// Every word of the section "Dangerous actions".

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

/** The summary of "Sign out" on a household tablet. */
export const signOutSummaryOnTablet = "Removes this tablet from the household.";

/** The second line of an action that waits for home to be reached. */
export const needsHomeSummary = "Needs home";

export const failureWords = {
  home_unreachable: "Home cannot be reached. Nothing was cleared.",
  no_answer: "Home has not answered yet. This app signs out when it does.",
  // Only a household tablet asks home before it resets.
  no_answer_reset:
    "Home has not answered yet. This tablet resets when it does.",
  confirmation_needed: "An admin has to confirm again. Nothing was cleared.",
  could_not_begin: "This app could not be cleared. Try again.",
  could_not_restart: "The app could not restart. Close it and open it again.",
};
