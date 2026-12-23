import type { AdminCodeCheck } from "./adminCodeCheck";

/**
 * Only for the proof script (`scripts/household-tablet-proof.sh`). It builds
 * its debug APK in the Vite mode "proof" with `VITE_HEEM_PROOF_ADMIN_CODE` set.
 * That one code is accepted, for any email address. `adminCodeCheckForBuild`
 * reaches this module only in that mode; any other build drops it.
 */
export function proofAdminCodeCheck(): AdminCodeCheck {
  const proofCode = import.meta.env.VITE_HEEM_PROOF_ADMIN_CODE as
    | string
    | undefined;
  return {
    requestCode: async () => Boolean(proofCode),
    checkCode: async (_email, code) => Boolean(proofCode) && code === proofCode,
  };
}
