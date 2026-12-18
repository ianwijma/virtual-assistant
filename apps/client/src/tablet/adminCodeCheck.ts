import { proofAdminCodeCheck } from "./adminCodeCheck.proof";

/**
 * How the tablet checks an admin for leaving kiosk mode (decisions 1797, 1798):
 * the server mails a six-digit code to an admin's email address, and says
 * whether a code is one of an admin of this household.
 */
export type AdminCodeCheck = {
  /** Asks the server to mail a code. False when it could not be asked. */
  requestCode: (email: string) => Promise<boolean>;
  /** Says whether the code is a valid sign-in code of an admin. */
  checkCode: (email: string, code: string) => Promise<boolean>;
};

/**
 * The check until the server can answer it: no code is sent and none is
 * accepted. The sheet that leaves kiosk mode says so in one line. No server
 * message for it exists yet (issue "Check an admin's sign-in code for leaving
 * kiosk mode on a household tablet").
 */
export const adminCodeCheckMissing: AdminCodeCheck = {
  requestCode: async () => false,
  checkCode: async () => false,
};

/**
 * The proof checker is chosen only by the explicit Vite mode "proof", which
 * only the proof script's build sets; a release build is "production".
 */
export const adminCodeCheckForBuild: AdminCodeCheck =
  import.meta.env.MODE === "proof"
    ? proofAdminCodeCheck()
    : adminCodeCheckMissing;
