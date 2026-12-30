import type { ResetApi } from "@heem/app-frame/platform";
import type { ConnectFailure } from "@heem/bridge";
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
 *   without a session first has the core connect afresh: when that signs in, an
 *   admin has to confirm.
 * - A sign-out needs home's answer to the removal of this device.
 */
export function createResetRules({
  isHousehold,
  connectAfresh,
  hasPlace,
  note,
}: {
  isHousehold: () => boolean;
  /**
   * Has the core connect anew, in place of a pause or of an attempt that hangs.
   * Resolves when this very attempt failed. An attempt that was replaced never
   * says that it did.
   */
  connectAfresh: () => Promise<unknown>;
  /** Whether this tab still has the web app, asked of the browser. */
  hasPlace: () => Promise<boolean>;
  /** Keep that this browser is to be cleared. */
  note: (kind: ResetKind) => void;
}) {
  // An answer stays after its connection, which home ends right behind it.
  let answer: OwnRemovalAnswer = "unanswered";
  let isSignedIn = false;
  // Home answered, on a version that signs nobody in on this page.
  let isOtherVersion = false;
  let isStopped = false;
  let isNoted = false;
  // Set while a reset waits for home.
  let endWait: ((hasSignedIn: boolean) => void) | undefined;

  /**
   * Whether home signs this browser in, on an attempt that begins now: until that
   * one fails, or its time is over.
   */
  const signsIn = async () => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      return await new Promise<boolean>((resolve) => {
        endWait = resolve;
        timer = setTimeout(() => resolve(false), SIGN_IN_WAIT_MS);
        connectAfresh().then(
          () => resolve(false),
          // The core has ended, which `stop` tells.
          () => {},
        );
      });
    } finally {
      clearTimeout(timer);
      endWait = undefined;
    }
  };

  const begin: ResetApi["begin"] = async (kind, { needsAnswer } = {}) => {
    // Asked again after a clearing that failed. Both kinds clear the same.
    if (isNoted) return;
    const waitsForHome =
      kind === "reset" &&
      !needsAnswer &&
      isHousehold() &&
      !isSignedIn &&
      answer === "unanswered";
    const hasSignedIn = waitsForHome && (await signsIn());
    // A tab that was paused may note nothing: another one may hold a new set-up.
    // Nothing is waited for between this and the note.
    if (!(await hasPlace()) || isStopped) {
      throw refusal("other", "This tab does not have the web app any more.");
    }
    if (hasSignedIn || (waitsForHome && isSignedIn)) throw needsAdmin();
    if (answer === "confirmation_needed") throw needsAdmin();
    if (waitsForHome && isOtherVersion) {
      throw refusal("other", "Home is in reach, on another version.");
    }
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
      isOtherVersion = false;
      endWait?.(true);
    },
    /**
     * Home answers, and signs nobody in on this page: it does not count as out of
     * reach, so a household browser is not reset without an admin.
     */
    onUpdateNeeded() {
      isOtherVersion = true;
    },
    /**
     * An attempt failed, or the connection was lost. `failure` says what kept an
     * attempt from being made: an older home is in reach too. The last attempt
     * that says it counts.
     */
    onNoConnection(failure?: ConnectFailure) {
      isSignedIn = false;
      if (failure) isOtherVersion = failure === "older_server";
      // It holds for its connection only, and without home anyone may reset a
      // household device.
      if (answer === "confirmation_needed") answer = "unanswered";
    },
    /** The core has ended: nothing may begin any more. */
    stop() {
      isStopped = true;
      endWait?.(false);
    },
  };
}
