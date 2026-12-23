import { Check } from "@heem/assets/icons";
import type { Bridge, EmailReference, Notification } from "@heem/bridge";
import { Banner, Button } from "@heem/ui";
import { type ReactNode, useEffect, useRef, useState } from "react";

/** How long the tick shows after a copy, in milliseconds, as the copy button of a field. */
const tickMs = 1_600;
/** How long a notice stays, in milliseconds, as in the clipboard launcher. */
const noticeMs = 4_000;

/** The words when the server has no code for the email any more. */
export const codeGoneWords = "The code is gone: the email is no longer kept.";
/** The words when the code could not be put on the clipboard. */
export const notCopiedWords = "Could not put it on the clipboard.";
/** The words when the server cannot be reached, as the chat bar says it. */
export const unreachableWords = "Cannot reach home right now";

/**
 * How long a touch waits for the server's answer, in milliseconds. The server
 * only looks up the code it kept when the email arrived.
 */
const answerWaitMs = 20_000;

export type CopyCodeButtonProps = {
  bridge: Bridge;
  /** The email whose code is copied. */
  email: EmailReference;
  /** A signed-in session is open: the server can be asked. */
  signedIn: boolean;
  /** The large button of an email's sheet. */
  large?: boolean;
  /** Tell the person that the copy failed. */
  onFailed: (words: string) => void;
};

/** Whether two references name an email in the same way, by the same id. */
function sameEmail(
  answered: EmailReference | undefined,
  asked: EmailReference,
): boolean {
  if (answered?.kind === "email") {
    return asked.kind === "email" && answered.email_id === asked.email_id;
  }
  return (
    answered?.kind === "notification" &&
    asked.kind === "notification" &&
    answered.notification_id === asked.notification_id
  );
}

/**
 * Settles with "lost" when the connection drops or the answer takes too long,
 * so a touch never waits for an answer that will not come.
 */
function whenLost(bridge: Bridge): {
  lost: Promise<"lost">;
  stop: () => void;
} {
  let stop = () => {};
  const lost = new Promise<"lost">((resolve) => {
    const timer = setTimeout(() => resolve("lost"), answerWaitMs);
    const unsubscribe = bridge.on("session.connect_failed", () =>
      resolve("lost"),
    );
    stop = () => {
      clearTimeout(timer);
      unsubscribe();
    };
  });
  return { lost, stop };
}

/**
 * The small primary Copy code of a new email's row. A touch asks the server for
 * the code and has the device put it on the clipboard, out of every history.
 * The code is held only for that moment and never logged. After the copy the
 * button shows the tick for a moment. A row that goes away while the server
 * answers, or a connection that drops, puts nothing on the clipboard.
 */
export function CopyCodeButton({
  bridge,
  email,
  signedIn,
  large,
  onFailed,
}: CopyCodeButtonProps) {
  const [waiting, setWaiting] = useState(false);
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const shown = useRef(true);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
      clearTimeout(timer.current);
    };
  }, []);

  const copy = async () => {
    if (!signedIn) {
      onFailed(unreachableWords);
      return;
    }
    setWaiting(true);
    const { lost, stop } = whenLost(bridge);
    try {
      const answer = await Promise.race([
        bridge.request("email.login_code.get", { email }),
        lost,
      ]);
      if (answer === "lost") {
        onFailed(unreachableWords);
        return;
      }
      // The row is gone: its email was removed while the server answered.
      if (!shown.current) return;
      const body = answer.body as {
        email?: EmailReference;
        login_code?: string | null;
      };
      const code =
        answer.type === "email.login_code" && sameEmail(body.email, email)
          ? body.login_code
          : undefined;
      if (!code) {
        onFailed(codeGoneWords);
        return;
      }
      const written = await bridge.request("clipboard.device_write_secret", {
        plain_text: code,
      });
      if (written.type !== "clipboard.device_secret_written") {
        onFailed(notCopiedWords);
        return;
      }
      if (!shown.current) return;
      setCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), tickMs);
    } catch {
      // The error may hold the request, so it is not logged.
      onFailed(notCopiedWords);
    } finally {
      stop();
      if (shown.current) setWaiting(false);
    }
  };

  return (
    <Button
      kind="primary"
      size={large ? "large" : "small"}
      block={large}
      waiting={waiting}
      icon={copied ? <Check /> : undefined}
      aria-label={copied ? "Copied" : "Copy code"}
      onClick={() => void copy()}
    >
      {copied ? "Copied" : "Copy code"}
    </Button>
  );
}

/**
 * Copy code on the rows of new emails that hold a login code, and the banner
 * that says when a copy failed. The server marks only a person's own email,
 * never a household mailbox's row and never the copy for a shared device.
 */
export function useCopyCode(
  bridge: Bridge,
  signedIn: boolean,
): {
  rowButtons: (notification: Notification) => ReactNode;
  /** The button for an email card: `large` in its sheet. */
  button: (email: EmailReference, large?: boolean) => ReactNode;
  notice: ReactNode;
} {
  const [failure, setFailure] = useState<string | undefined>();
  useEffect(() => {
    if (!failure) return;
    const timer = window.setTimeout(() => setFailure(undefined), noticeMs);
    return () => window.clearTimeout(timer);
  }, [failure]);

  const button = (email: EmailReference, large?: boolean) => (
    <CopyCodeButton
      bridge={bridge}
      email={email}
      large={large}
      signedIn={signedIn}
      onFailed={setFailure}
    />
  );

  return {
    button,
    rowButtons: (notification) =>
      notification.has_login_code
        ? button({
            kind: "notification",
            notification_id: notification.notification_id,
          })
        : undefined,
    notice: failure ? (
      <Banner kind="error" className="mb-3">
        {failure}
      </Banner>
    ) : null,
  };
}
