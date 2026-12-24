// The order of a reset and of a sign out on a client: the server is asked to
// remove the device, the app's own side notes what to clear, and a restart
// clears it.

import type { Bridge } from "@heem/bridge";

export type ResetKind = "reset" | "sign_out";

/** Why it did not work. `words.ts` has a line for each. */
export type ResetFailure =
  | "home_unreachable"
  | "confirmation_needed"
  | "could_not_begin"
  | "could_not_restart";

export type ResetDependencies = {
  bridge: Pick<Bridge, "on" | "request">;
  /** This device's own id, when it is known. */
  deviceId?: string;
  signedIn: boolean;
  /**
   * A household tablet, whose reset an admin confirms: while signed in, the
   * server is asked before anything is noted to be cleared.
   */
  adminConfirms?: boolean;
  /** Note what the next start clears. Rejects when it may not or cannot. */
  begin: (kind: ResetKind) => Promise<void>;
  restart: () => Promise<void>;
  /** The time limits, in milliseconds. */
  waitMs?: { removal?: number; forget?: number };
};

const REMOVAL_WAIT_MS = 10_000;
const FORGET_WAIT_MS = 5_000;

/** What the server answered; "unreachable" is no answer. */
type Removal = "done" | "error" | "confirmation_needed" | "unreachable";

/** Ask the server to remove this device. */
async function removeDevice(
  bridge: ResetDependencies["bridge"],
  device: string,
  waitMs: number,
): Promise<Removal> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stop: (() => void) | undefined;
  const lost = new Promise<Removal>((resolve) => {
    timer = setTimeout(() => resolve("unreachable"), waitMs);
    // A message kept from before is handed over inside `on`: not a new loss.
    let armed = false;
    stop = bridge.on("session.connect_failed", () => {
      if (armed) resolve("unreachable");
    });
    armed = true;
  });
  const answered = bridge.request("devices.revoke", { device }).then(
    (answer): Removal => {
      if (answer.type === "devices.done") return "done";
      return answer.type === "admin_confirmation.needed"
        ? "confirmation_needed"
        : "error";
    },
    (): Removal => "unreachable",
  );
  try {
    return await Promise.race([answered, lost]);
  } finally {
    clearTimeout(timer);
    stop?.();
  }
}

/** Forget the sign-in. A failure does not matter: the restart clears it too. */
async function forgetSignIn(
  bridge: ResetDependencies["bridge"],
  waitMs: number,
) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      bridge.request("session.forget_sign_in", {}),
      new Promise((resolve) => {
        timer = setTimeout(resolve, waitMs);
      }),
    ]);
  } catch {
    // Ignored.
  } finally {
    clearTimeout(timer);
  }
}

async function accepted(step: () => Promise<void>): Promise<boolean> {
  try {
    await step();
    return true;
  } catch {
    return false;
  }
}

/**
 * Runs a reset or a sign out. Gives why it did not work, or nothing when the
 * app is restarting.
 */
export async function runReset(
  kind: ResetKind,
  {
    bridge,
    deviceId,
    signedIn,
    adminConfirms,
    begin,
    restart,
    waitMs,
  }: ResetDependencies,
): Promise<ResetFailure | undefined> {
  // Send nothing without a connection: the core queues messages while it
  // connects, and a queued removal would run after we said it did not.
  const device = signedIn ? deviceId : undefined;
  const remove = (id: string) =>
    removeDevice(bridge, id, waitMs?.removal ?? REMOVAL_WAIT_MS);
  if (kind === "reset") {
    // A reset goes on whatever the server says, except that an admin has to
    // confirm first. Where that can happen, the server is asked first.
    const askFirst = adminConfirms && device !== undefined;
    if (askFirst && (await remove(device)) === "confirmation_needed")
      return "confirmation_needed";
    if (!(await accepted(() => begin(kind)))) return "could_not_begin";
    if (!askFirst && device !== undefined) await remove(device);
  } else if (device === undefined) {
    // Accepted only when the app's side saw the server's answer before, on a
    // try that failed after it.
    if (!(await accepted(() => begin(kind)))) return "home_unreachable";
  } else {
    const removal = await remove(device);
    // Always asked: the app's own side saw the server's answer and decides.
    if (!(await accepted(() => begin(kind)))) {
      if (removal === "confirmation_needed") return "confirmation_needed";
      if (removal === "unreachable") return "home_unreachable";
      return "could_not_begin";
    }
  }
  await forgetSignIn(bridge, waitMs?.forget ?? FORGET_WAIT_MS);
  return (await accepted(restart)) ? undefined : "could_not_restart";
}
