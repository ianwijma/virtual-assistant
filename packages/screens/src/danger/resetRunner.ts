// The order of a reset and of a sign out on a client: the server is asked to
// remove the device, the app's own side notes what to clear, and a restart
// clears it. One runner lives for the whole run of the app, outside the
// screens, so leaving the settings loses nothing.

import type { Bridge, RevokeDevice } from "@heem/bridge";

export type ResetKind = "reset" | "sign_out";

/** Why it did not work. `words.ts` has a line for each. */
export type ResetFailure =
  | "home_unreachable"
  | "no_answer"
  | "no_answer_reset"
  | "confirmation_needed"
  | "could_not_begin"
  | "could_not_restart";

/** What `begin` may reject with, to say why. */
export type BeginRefusal = {
  kind: "confirmation_needed" | "other";
  message: string;
};

export type BeginOptions = { needsAnswer?: boolean };

export type ResetDependencies = {
  bridge: Pick<Bridge, "on" | "request">;
  /**
   * Note what the next start clears. Rejects when it may not or cannot, with a
   * `BeginRefusal` where the reason is known. On a household tablet without a
   * session it first has the app try to connect, so a reset can take a while.
   * With `needsAnswer` it never waits, and rejects unless the app's side saw
   * an answer of the server that allows it.
   */
  begin: (kind: ResetKind, options?: BeginOptions) => Promise<void>;
  restart: () => Promise<void>;
  /** The time limits, in milliseconds. */
  waitMs?: { removal?: number; forget?: number };
};

/** How this device stands at the moment of a press. */
export type ResetPress = {
  /** This device's own id, when it is known. */
  deviceId?: string;
  signedIn: boolean;
  /**
   * A household device, whose reset an admin confirms: while signed in, the
   * server is asked before anything is noted to be cleared, and the device is
   * removed. Left out it is a person's own, which home keeps in the list.
   */
  adminConfirms?: boolean;
};

export type ResetState = {
  /** What runs now. */
  working?: ResetKind;
  /** The last try that did not work, until it is dismissed or tried again. */
  failed?: { kind: ResetKind; failure: ResetFailure };
  /** Everything else is done for this one: only the restart is left. */
  restartDue?: ResetKind;
  /**
   * What the answer finishes that home still owes after the time limit. "Keep"
   * closes the row and does not take it back (decision 2078).
   */
  waiting?: ResetKind;
};

export type ResetRunner = {
  subscribe: (listener: () => void) => () => void;
  getSnapshot: () => ResetState;
  /** Does nothing while a run is open. */
  run: (kind: ResetKind, press: ResetPress) => Promise<void>;
  /** Forget the last failure. */
  dismiss: () => void;
};

const REMOVAL_WAIT_MS = 10_000;
const FORGET_WAIT_MS = 5_000;

/** How a removal ended; "lost" is a connection lost before the answer. */
type Removal = "done" | "error" | "confirmation_needed" | "lost";

/** A removal the server was asked for and has not answered. */
type OpenRemoval = { answer: Promise<Removal>; followed: boolean };

/**
 * Ask the server to remove this device, or with `keeps_device` only to end its
 * sign-in. It waits as long as it takes.
 */
async function removeDevice(
  bridge: ResetDependencies["bridge"],
  asked: RevokeDevice,
): Promise<Removal> {
  let stop: (() => void) | undefined;
  const lost = new Promise<Removal>((resolve) => {
    // A message kept from before is handed over inside `on`: not a new loss.
    let armed = false;
    stop = bridge.on("session.connect_failed", () => {
      if (armed) resolve("lost");
    });
    armed = true;
  });
  const answered = bridge.request("devices.revoke", asked).then(
    (answer): Removal => {
      if (answer.type === "devices.done") return "done";
      return answer.type === "admin_confirmation.needed"
        ? "confirmation_needed"
        : "error";
    },
    (): Removal => "lost",
  );
  try {
    return await Promise.race([answered, lost]);
  } finally {
    stop?.();
  }
}

/** The result of `promise`, or `late` once the time is over. */
async function within<T, L>(
  promise: Promise<T>,
  waitMs: number,
  late: L,
): Promise<T | L> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      promise,
      new Promise<L>((resolve) => {
        timer = setTimeout(() => resolve(late), waitMs);
      }),
    ]);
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

export function createResetRunner({
  bridge,
  begin,
  restart,
  waitMs,
}: ResetDependencies): ResetRunner {
  const removalWait = waitMs?.removal ?? REMOVAL_WAIT_MS;
  const forgetWait = waitMs?.forget ?? FORGET_WAIT_MS;
  let state: ResetState = {};
  const listeners = new Set<() => void>();
  // At most one removal is open at a time.
  let open: OpenRemoval | undefined;

  /** What is not named goes, but for what is still to come. */
  const set = (next: ResetState) => {
    const { restartDue, waiting } = state;
    state = { restartDue, waiting, ...next };
    for (const listener of listeners) listener();
  };

  /**
   * The open removal, or else a new one for this device, if it is signed in. A
   * personal device stays in the list, so that it can be chosen again later; a
   * household device, which an admin confirms, goes.
   */
  const removal = ({
    deviceId,
    signedIn,
    adminConfirms,
  }: ResetPress): OpenRemoval | undefined => {
    if (open || !signedIn || deviceId === undefined) return open;
    const asked = {
      device: deviceId,
      ...(adminConfirms ? {} : { keeps_device: true }),
    };
    open = {
      followed: false,
      answer: removeDevice(bridge, asked).then((ended) => {
        open = undefined;
        return ended;
      }),
    };
    return open;
  };

  const answerOf = (request: OpenRemoval) =>
    within(request.answer, removalWait, "no_answer" as const);

  /** Gives nothing when noted, or else why not. */
  const noteToClear = async (
    kind: ResetKind,
    options?: BeginOptions,
  ): Promise<"confirmation_needed" | "could_not_begin" | undefined> => {
    try {
      await begin(kind, options);
    } catch (refusal) {
      return (refusal as Partial<BeginRefusal> | undefined)?.kind ===
        "confirmation_needed"
        ? "confirmation_needed"
        : "could_not_begin";
    }
    set({ working: kind, waiting: undefined });
    return undefined;
  };

  const restartNow = async (): Promise<ResetFailure | undefined> =>
    (await accepted(restart)) ? undefined : "could_not_restart";

  const forgetAndRestart = async () => {
    // A failure does not matter: the restart clears the sign-in too.
    await accepted(async () => {
      await within(
        bridge.request("session.forget_sign_in", {}),
        forgetWait,
        undefined,
      );
    });
    return restartNow();
  };

  /** Show `kind` as working while `flow` runs, then what went wrong. */
  const work = async (
    kind: ResetKind,
    flow: () => Promise<ResetFailure | undefined>,
  ) => {
    set({ working: kind });
    const failure = await flow();
    // It works until the app is gone.
    if (failure === undefined) return;
    set({
      failed: { kind, failure },
      restartDue: failure === "could_not_restart" ? kind : state.restartDue,
    });
  };

  /**
   * The answer came after the time limit. It counts as a prompt one does,
   * whatever became of the line on screen.
   */
  const finishLate = (ended: Removal) => {
    const { waiting: kind, working } = state;
    set({ working, waiting: undefined });
    // A run that is open and waits for this answer handles it itself.
    if (!kind || working) return;
    void work(kind, () =>
      kind === "reset" ? resetAfter(ended) : signOutAfter(ended),
    );
  };

  /** Go on with a reset that asked the server first. */
  const resetAfter = async (
    ended: Removal,
  ): Promise<ResetFailure | undefined> => {
    if (ended === "confirmation_needed") return "confirmation_needed";
    // Lost before the answer: it goes on only if the app's side saw the yes,
    // never because home is now out of reach.
    const needsAnswer = ended === "lost";
    const refused = await noteToClear("reset", { needsAnswer });
    if (!refused) return forgetAndRestart();
    if (refused === "confirmation_needed") return refused;
    return needsAnswer ? "home_unreachable" : refused;
  };

  const signOutAfter = async (
    ended: Removal,
  ): Promise<ResetFailure | undefined> => {
    // Always asked: the app's own side saw the server's answer and decides.
    const refused = await noteToClear("sign_out");
    if (!refused) return forgetAndRestart();
    if (ended === "confirmation_needed") return "confirmation_needed";
    if (refused === "confirmation_needed") return refused;
    return ended === "lost" ? "home_unreachable" : refused;
  };

  const followUp = (request: OpenRemoval, kind: ResetKind) => {
    set({ working: kind, waiting: kind });
    if (request.followed) return;
    request.followed = true;
    void request.answer.then(finishLate);
  };

  // Both send nothing without a connection: the core queues messages while it
  // connects, and a queued removal would run after we said it did not.
  const reset = async (
    press: ResetPress,
  ): Promise<ResetFailure | undefined> => {
    // A reset goes on whatever the server says, except that an admin has to
    // confirm first. Where that can happen, the server is asked first.
    const asked = press.adminConfirms ? removal(press) : undefined;
    if (asked) {
      const ended = await answerOf(asked);
      if (ended === "no_answer") {
        followUp(asked, "reset");
        return "no_answer_reset";
      }
      return resetAfter(ended);
    }
    const refused = await noteToClear("reset");
    if (refused) return refused;
    const request = removal(press);
    if (request) await answerOf(request);
    return forgetAndRestart();
  };

  const signOut = async (
    press: ResetPress,
  ): Promise<ResetFailure | undefined> => {
    const request = removal(press);
    if (!request) {
      // Accepted only when the app's side saw the server's answer before, on
      // a try that failed after it.
      const refused = await noteToClear("sign_out");
      if (!refused) return forgetAndRestart();
      return refused === "confirmation_needed" ? refused : "home_unreachable";
    }
    const ended = await answerOf(request);
    if (ended === "no_answer") {
      followUp(request, "sign_out");
      return "no_answer";
    }
    return signOutAfter(ended);
  };

  return {
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    getSnapshot: () => state,
    run: async (kind, press) => {
      if (state.working) return;
      await work(kind, () => {
        // Everything else is done: only the restart is tried again.
        if (state.restartDue === kind) return restartNow();
        return kind === "reset" ? reset(press) : signOut(press);
      });
    },
    dismiss: () => {
      if (state.failed) set({});
    },
  };
}
