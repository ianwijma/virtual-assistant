import { Check } from "@heem/assets/icons";
import type { Bridge, Notification } from "@heem/bridge";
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

export type CopyCodeButtonProps = {
  bridge: Bridge;
  /** The notification of the new email. */
  notificationId: string;
  /** Tell the person that the copy failed. */
  onFailed: (words: string) => void;
};

/**
 * The small primary Copy code of a new email's row. A touch asks the server for
 * the code and has the device put it on the clipboard, out of every history.
 * The code is held only for that moment and never logged. After the copy the
 * button shows the tick for a moment.
 */
export function CopyCodeButton({
  bridge,
  notificationId,
  onFailed,
}: CopyCodeButtonProps) {
  const [waiting, setWaiting] = useState(false);
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const copy = async () => {
    setWaiting(true);
    try {
      const answer = await bridge.request("email.login_code.get", {
        notification_id: notificationId,
      });
      const code =
        answer.type === "email.login_code"
          ? (answer.body as { login_code?: string | null }).login_code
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
      setCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), tickMs);
    } catch {
      // The error may hold the request, so it is not logged.
      onFailed(notCopiedWords);
    } finally {
      setWaiting(false);
    }
  };

  return (
    <Button
      kind="primary"
      size="small"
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
export function useCopyCode(bridge: Bridge): {
  rowButtons: (notification: Notification) => ReactNode;
  notice: ReactNode;
} {
  const [failure, setFailure] = useState<string | undefined>();
  useEffect(() => {
    if (!failure) return;
    const timer = window.setTimeout(() => setFailure(undefined), noticeMs);
    return () => window.clearTimeout(timer);
  }, [failure]);

  return {
    rowButtons: (notification) =>
      notification.has_login_code ? (
        <CopyCodeButton
          bridge={bridge}
          notificationId={notification.notification_id}
          onFailed={setFailure}
        />
      ) : undefined,
    notice: failure ? (
      <Banner kind="error" className="mb-3">
        {failure}
      </Banner>
    ) : null,
  };
}
