/** Says whether a code is a sign-in code of an admin of this household. */
export type AdminCodeCheck = (code: string) => Promise<boolean>;

/**
 * The check until the server can answer it: no code is accepted. The sheet that
 * leaves kiosk mode says so in one line. It is replaced when the open question
 * "How does the tablet check the admin's code for leaving kiosk mode?"
 * (docs/open-questions.md) is answered; no server message for it exists.
 */
export const adminCodeCheckMissing: AdminCodeCheck = async () => false;

/**
 * Only for the proof script (`scripts/household-tablet-proof.sh`): it builds
 * its debug APK with `VITE_HEEM_PROOF_ADMIN_CODE` set, and that one code is
 * accepted. A build without the variable, which is every release build, holds
 * no code and uses the missing check.
 */
const proofAdminCode = import.meta.env.VITE_HEEM_PROOF_ADMIN_CODE as
  | string
  | undefined;

export const adminCodeCheckForBuild: AdminCodeCheck = proofAdminCode
  ? async (code) => code === proofAdminCode
  : adminCodeCheckMissing;
