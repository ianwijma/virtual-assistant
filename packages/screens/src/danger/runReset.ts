// The order of a reset and of a sign out on a client: the server removes the
// device, the app's own side notes what to clear, and a restart clears it.

import type { Bridge } from "@heem/bridge";

export type ResetKind = "reset" | "sign_out";

/** Why it did not work. `words.ts` has a line for each. */
export type ResetFailure =
  | "home_unreachable"
  | "server_refused"
  | "could_not_begin"
  | "could_not_restart";

export type ResetDependencies = {
  bridge: Pick<Bridge, "on" | "request">;
  /** This device's own id, when it is known. */
  deviceId?: string;
  signedIn: boolean;
  /** Note what the next start clears. Rejects when it may not or cannot. */
  begin: (kind: ResetKind) => Promise<void>;
  restart: () => Promise<void>;
  /** The time limits, in milliseconds. */
  waitMs?: { removal?: number; forget?: number };
};

const REMOVAL_WAIT_MS = 10_000;
const FORGET_WAIT_MS = 5_000;

type Removal = "done" | "refused" | "unreachable";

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
    (answer): Removal => (answer.type === "devices.done" ? "done" : "refused"),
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
  { bridge, deviceId, signedIn, begin, restart, waitMs }: ResetDependencies,
): Promise<ResetFailure | undefined> {
  const removalWait = waitMs?.removal ?? REMOVAL_WAIT_MS;
  if (kind === "reset") {
    if (!(await accepted(() => begin(kind)))) return "could_not_begin";
    // A reset goes on whatever the server says.
    if (signedIn && deviceId !== undefined)
      await removeDevice(bridge, deviceId, removalWait);
  } else {
    // Send nothing without a connection: the core queues messages while it
    // connects, and a queued removal would run after we said it did not.
    if (!signedIn || deviceId === undefined) return "home_unreachable";
    const removal = await removeDevice(bridge, deviceId, removalWait);
    // Always asked: the app's own side saw the server's answer and decides.
    if (!(await accepted(() => begin(kind)))) {
      if (removal === "refused") return "server_refused";
      if (removal === "unreachable") return "home_unreachable";
      return "could_not_begin";
    }
  }
  await forgetSignIn(bridge, waitMs?.forget ?? FORGET_WAIT_MS);
  return (await accepted(restart)) ? undefined : "could_not_restart";
}
