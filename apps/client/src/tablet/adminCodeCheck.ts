import type {
  AdminConfirmationAccepted,
  AdminConfirmationRefused,
  Bridge,
  Envelope,
} from "@heem/bridge";

export type CodeRequestAnswer = "asked" | "too_many_tries" | "unreachable";

export type CodeCheckAnswer =
  | { result: "accepted"; validForSeconds: number }
  | { result: "wrong" | "too_many_tries" | "unreachable" };

/**
 * How the tablet checks an admin, for leaving kiosk mode and for removing this
 * tablet (decisions 1824, 1825): the server mails a six-digit code to an
 * admin's email address, and says whether a code is one of an admin of this
 * household.
 */
export type HomeAdminCodeCheck = {
  requestCode: (email: string) => Promise<CodeRequestAnswer>;
  checkCode: (email: string, code: string) => Promise<CodeCheckAnswer>;
};

const ANSWER_WAIT_MS = 10_000;

/** The answer, or nothing when it fails, the connection drops or time is up. */
async function answerWithin(
  bridge: Pick<Bridge, "on">,
  request: Promise<Envelope>,
  waitMs: number,
): Promise<Envelope | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stop: (() => void) | undefined;
  const lost = new Promise<undefined>((resolve) => {
    timer = setTimeout(() => resolve(undefined), waitMs);
    // A message kept from before is handed over inside `on`: not a new loss.
    let armed = false;
    stop = bridge.on("session.connect_failed", () => {
      if (armed) resolve(undefined);
    });
    armed = true;
  });
  try {
    return await Promise.race([request.catch(() => undefined), lost]);
  } finally {
    clearTimeout(timer);
    stop?.();
  }
}

function refusalOf(answer: Envelope | undefined) {
  return answer?.type === "admin_confirmation.refused"
    ? (answer.body as AdminConfirmationRefused).reason
    : undefined;
}

/**
 * The check over the bridge. Any answer it does not know, such as
 * `permission.denied`, counts as not possible, never as accepted.
 */
export function bridgeAdminCodeCheck(
  bridge: Pick<Bridge, "on" | "request">,
  waitMs = ANSWER_WAIT_MS,
): HomeAdminCodeCheck {
  return {
    async requestCode(email) {
      const answer = await answerWithin(
        bridge,
        bridge.request("admin_confirmation.request_code", { email }),
        waitMs,
      );
      if (answer?.type === "admin_confirmation.code_requested") return "asked";
      return refusalOf(answer) === "too_many_tries"
        ? "too_many_tries"
        : "unreachable";
    },
    async checkCode(email, code) {
      const answer = await answerWithin(
        bridge,
        bridge.request("admin_confirmation.check_code", { email, code }),
        waitMs,
      );
      if (answer?.type === "admin_confirmation.accepted")
        return {
          result: "accepted",
          validForSeconds: (answer.body as AdminConfirmationAccepted)
            .valid_for_seconds,
        };
      return { result: refusalOf(answer) ?? "unreachable" };
    },
  };
}
