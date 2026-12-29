import type { ResetApi } from "@heem/app-frame/platform";
import type { OwnRemovalAnswer } from "@heem/bridge/saved-copy-worker";
import type { BeginRefusal, ResetKind } from "@heem/screens";

/**
 * How long home gets to sign a household browser in, before its reset counts
 * home as out of reach.
 */
export const SIGN_IN_WAIT_MS = 15_000;

const refusal = (kind: BeginRefusal["kind"], message: string) =>
  Object.assign(new Error(message), { kind }) satisfies BeginRefusal;

const needsAdmin = () =>
  refusal("confirmation_needed", "An admin has to confirm first.");

export type ResetRules = ReturnType<typeof createResetRules>;

/**
 * When a reset or a sign-out of this browser may begin, for one core. The rules
 * are those of the installed app (`apps/client/src-tauri/src/reset`):
 *
 * - A reset needs no answer of home, unless it said that an admin has to
 *   confirm. A household browser that is signed in waits for the answer. One
 *   without a session first has the core try to connect: when that signs in,
 *   an admin has to confirm.
 * - A sign-out needs home's answer to the removal of this device.
 */
export function createResetRules({
  isHousehold,
  retryConnection,
  note,
}: {
  isHousehold: () => boolean;
  /** Ends the core's pause between two attempts. Does nothing outside one. */
  retryConnection: () => void;
  /** Keep that this browser is to be cleared. */
  note: (kind: ResetKind) => void;
}) {
  // An answer stays after its connection, which home ends right behind it.
  let answer: OwnRemovalAnswer = "unanswered";
  let isSignedIn = false;
  let isStopped = false;
  let isNoted = false;
  // Set while a reset waits for home.
  let hearWhileWaiting:
    | ((event: "signed_in" | "failed" | "stopped") => void)
    | undefined;

  /** Whether home signs this browser in within the time. */
  const signsIn = () =>
    new Promise<boolean>((resolve) => {
      const end = (hasSignedIn: boolean) => {
        clearTimeout(timer);
        hearWhileWaiting = undefined;
        resolve(hasSignedIn);
      };
      const timer = setTimeout(() => end(false), SIGN_IN_WAIT_MS);
      let failures = 0;
      hearWhileWaiting = (event) => {
        if (event !== "failed") end(event === "signed_in");
        // The first may be of an attempt from before the press, since the core
        // does not say so. The one after it began later.
        else if (++failures > 1) end(false);
        else retryConnection();
      };
      retryConnection();
    });

  const begin: ResetApi["begin"] = async (kind, { needsAnswer } = {}) => {
    // Asked again after a clearing that failed. Both kinds clear the same.
    if (isNoted) return;
    const waitsForHome =
      kind === "reset" &&
      !needsAnswer &&
      isHousehold() &&
      !isSignedIn &&
      answer === "unanswered";
    if (waitsForHome && (await signsIn())) throw needsAdmin();
    if (isStopped) throw refusal("other", "This tab has no core any more.");
    if (answer === "confirmation_needed") throw needsAdmin();
    const needsHome =
      kind === "sign_out" || needsAnswer || (isHousehold() && isSignedIn);
    if (answer === "unanswered" && needsHome) {
      throw refusal("other", "Home has not answered the removal.");
    }
    note(kind);
    isNoted = true;
    answer = "unanswered";
  };

  return {
    begin,
    isNoted: () => isNoted,
    /** Home answered this device's own removal, or was asked for it. */
    onOwnRemoval(next: OwnRemovalAnswer) {
      answer = next;
    },
    onSignedIn() {
      isSignedIn = true;
      hearWhileWaiting?.("signed_in");
    },
    /** An attempt failed, or the connection was lost. */
    onNoConnection() {
      isSignedIn = false;
      // It holds for its connection only, and without home anyone may reset a
      // household device.
      if (answer === "confirmation_needed") answer = "unanswered";
      hearWhileWaiting?.("failed");
    },
    /** The core has ended: nothing may begin any more. */
    stop() {
      isStopped = true;
      hearWhileWaiting?.("stopped");
    },
  };
}
