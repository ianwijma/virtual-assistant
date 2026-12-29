import type {
  Bridge,
  Envelope,
  GoogleCode,
  GoogleRefused,
  GoogleRefusedReason,
  SignInMethods,
} from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";
import { askInBackground, askWithLimit } from "../quiet/waits";

/** How often the server is asked whether the person is done on Google's page. */
export const GOOGLE_CHECK_MS = 3000;

/** How long one answer may take. A phone drops its connection while its person is on Google's page. */
const ANSWER_WAIT_MS = 20_000;

const REFUSED_LINES: Record<GoogleRefusedReason, string> = {
  not_set_up: "Signing in with Google is not set up here.",
  denied: "You said no on Google's page.",
  expired: "That code has run out. Ask for a new one.",
  unknown_account:
    "Nobody here has this Google account. Sign in with your email, and link the account on your own page.",
  account_taken: "Somebody else here has this Google account.",
  too_many_tries: "Too many codes were asked for. Try again later.",
  unavailable: "Google cannot be reached now. Try again later.",
};

function refusalOf(answer: Envelope): Error {
  const { reason } = (answer.body ?? {}) as Partial<GoogleRefused>;
  return new Error(
    (reason && REFUSED_LINES[reason]) ?? "The server did not accept this.",
  );
}

async function inTime(ask: () => Promise<Envelope>): Promise<Envelope> {
  const { answer, giveUp } = askWithLimit(ask);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(
      () => reject(new Error("The server gave no answer. Try again.")),
      ANSWER_WAIT_MS,
    );
  });
  try {
    return await Promise.race([answer, late]);
  } finally {
    clearTimeout(timer);
    giveUp();
  }
}

/** The messages of the two things a code is for. */
const MESSAGES = {
  signIn: {
    start: "signin.google_start",
    check: "signin.google_check",
    cancel: "signin.google_cancel",
    done: "signin.accepted",
  },
  link: {
    start: "google_accounts.link",
    check: "google_accounts.link_check",
    cancel: "google_accounts.link_cancel",
    done: "google_accounts.list",
  },
} as const;

/** Whether this household can sign in with Google. */
export function useHasGoogle(bridge: Bridge, asks = true): boolean {
  const [hasGoogle, setHasGoogle] = useState(false);
  useEffect(() => {
    if (!asks) return;
    let current = true;
    askInBackground(() => bridge.request("signin.methods_read", {})).then(
      (answer) => {
        if (current && answer.type === "signin.methods") {
          setHasGoogle((answer.body as SignInMethods).has_google);
        }
      },
      // Without an answer there is the mailed code.
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [bridge, asks]);
  return hasGoogle;
}

/**
 * A code the person types on Google's page. While there is one, the server is
 * asked from time to time whether that is done, and at once when the person
 * comes back to this page. `onDone` gets the server's answer, and may throw.
 */
export function useGoogleCode(
  bridge: Bridge,
  codeIsFor: keyof typeof MESSAGES,
  onDone: (body: unknown) => void | Promise<void>,
) {
  const [code, setCode] = useState<GoogleCode>();
  const [isStarting, setIsStarting] = useState(false);
  const [problem, setProblem] = useState("");
  const done = useRef(onDone);
  done.current = onDone;
  const messages = MESSAGES[codeIsFor];
  // Goes up when the page is gone or the person chose another way.
  const latest = useRef(0);
  useEffect(
    () => () => {
      latest.current += 1;
    },
    [],
  );

  const start = useCallback(async () => {
    latest.current += 1;
    const mine = latest.current;
    setIsStarting(true);
    setProblem("");
    try {
      const answer = await inTime(() => bridge.request(messages.start, {}));
      if (answer.type !== "signin.google_code") throw refusalOf(answer);
      const started = answer.body as GoogleCode;
      if (mine === latest.current) setCode(started);
      else {
        const { attempt_token } = started;
        bridge.send(messages.cancel, { attempt_token });
      }
    } catch (error) {
      if (mine === latest.current) {
        setProblem(error instanceof Error ? error.message : String(error));
      }
    } finally {
      if (mine === latest.current) setIsStarting(false);
    }
  }, [bridge, messages]);

  const stop = useCallback(() => {
    latest.current += 1;
    setIsStarting(false);
    setCode(undefined);
    setProblem("");
  }, []);

  useEffect(() => {
    if (!code) return;
    const { attempt_token } = code;
    const expiresAt = Date.now() + code.valid_for_ms;
    let current = true;
    // The attempt came to an end by itself: there is nothing to cancel.
    let isOver = false;
    let isAsking = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const expire = () => {
      setProblem(REFUSED_LINES.expired);
      setCode(undefined);
    };
    // Also without a connection, when the server cannot say it.
    const expiry = setTimeout(expire, code.valid_for_ms);
    const check = async () => {
      if (isAsking || !current) return;
      // The timers of a device that slept are late.
      if (Date.now() >= expiresAt) {
        expire();
        return;
      }
      isAsking = true;
      clearTimeout(timer);
      const answer = await inTime(
        () =>
          askInBackground(() =>
            bridge.request(messages.check, { attempt_token }),
          ),
        // Away for a moment: the next check asks again.
      ).catch(() => undefined);
      isAsking = false;
      if (!current) return;
      if (!answer || answer.type === "signin.google_waiting") {
        timer = setTimeout(() => void check(), GOOGLE_CHECK_MS);
        return;
      }
      isOver = true;
      clearTimeout(expiry);
      try {
        if (answer.type !== messages.done) throw refusalOf(answer);
        await done.current(answer.body);
      } catch (error) {
        if (current) {
          setProblem(error instanceof Error ? error.message : String(error));
        }
      }
      if (current) setCode(undefined);
    };
    timer = setTimeout(() => void check(), GOOGLE_CHECK_MS);
    const onReturn = () => {
      if (document.visibilityState === "visible") void check();
    };
    document.addEventListener("visibilitychange", onReturn);
    return () => {
      current = false;
      clearTimeout(timer);
      clearTimeout(expiry);
      document.removeEventListener("visibilitychange", onReturn);
      // The person went back or left the page.
      if (!isOver) bridge.send(messages.cancel, { attempt_token });
    };
  }, [code, bridge, messages]);

  return { code, isStarting, problem, start, stop };
}
