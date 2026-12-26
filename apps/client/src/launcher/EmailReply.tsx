import type { Bridge } from "@heem/bridge";
import { emailWords, useEmail } from "@heem/screens";
import { Banner, Button, Field, Surface } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { emailReplies, outcomeWords, useHeldReply } from "./emailReplies";

export type EmailReplyProps = {
  bridge: Bridge;
  notificationId: string;
  /** The connection to the server is open. */
  signedIn: boolean;
  text: string;
  onTextChange: (text: string) => void;
  onFocusChange: (focused: boolean) => void;
  /** Esc in the field. */
  onLeave: () => void;
};

/**
 * A reply to an email in the person's own words (decision 2311). Enter shows
 * the address, the subject and the text once more; only Send sends them.
 */
export function EmailReply({
  bridge,
  notificationId,
  signedIn,
  text,
  onTextChange,
  onFocusChange,
  onLeave,
}: EmailReplyProps) {
  const email = useEmail(bridge, {
    kind: "notification",
    notification_id: notificationId,
  });
  const held = useHeldReply(bridge, notificationId);
  const [checking, setChecking] = useState(false);
  const part = useRef<HTMLDivElement>(null);
  const waiting = held?.state === "waiting";
  const words = text.trim();
  // Shown while it is on its way too, also when the view was left meanwhile.
  const shownForCheck =
    typeof email !== "string" && words !== "" && (checking || waiting);

  // The keyboard goes with the step: Send, or back to the field.
  const wasShown = useRef(false);
  useEffect(() => {
    if (shownForCheck === wasShown.current) return;
    wasShown.current = shownForCheck;
    part.current
      ?.querySelector<HTMLElement>(shownForCheck ? "[data-send]" : "textarea")
      ?.focus();
  }, [shownForCheck]);

  const to =
    typeof email === "string" ? (
      emailWords[email]
    ) : (
      <>
        To {email.reply_address} · {email.reply_subject}
      </>
    );

  return (
    <div ref={part}>
      {shownForCheck ? (
        // biome-ignore lint/a11y/noStaticElementInteractions: Esc and a held Enter are caught where they bubble up
        <div
          onKeyDown={(event) => {
            // The Enter that opened this, still held down, never sends.
            if (event.key === "Enter" && event.repeat) event.preventDefault();
            if (event.key === "Escape" && !waiting) {
              event.preventDefault();
              setChecking(false);
            }
          }}
        >
          <Surface className="flex flex-col gap-2 p-3">
            <div className="type-heading text-text">Send this email?</div>
            <div className="type-caption break-words text-text-2">{to}</div>
            <p className="type-body m-[0] whitespace-pre-wrap break-words text-text">
              {words}
            </p>
            <div className="mt-2 flex gap-2">
              <Button
                data-send
                size="small"
                kind="primary"
                waiting={waiting}
                onClick={() => {
                  if (waiting) return;
                  setChecking(false);
                  emailReplies(bridge).send(
                    notificationId,
                    email.reply_address,
                    words,
                    signedIn,
                  );
                }}
              >
                Send
              </Button>
              <Button
                size="small"
                disabled={waiting}
                onClick={() => setChecking(false)}
              >
                Change
              </Button>
            </div>
          </Surface>
        </div>
      ) : (
        <>
          {held && held.state !== "waiting" && held.state !== "sent" ? (
            <Banner kind="error" className="mb-3 rounded-md">
              {outcomeWords[held.state]}
            </Banner>
          ) : null}
          <div className="type-caption mb-2 break-words text-text-2">{to}</div>
          <Field
            multiline
            aria-label="Your reply"
            placeholder="Reply, then Enter to check it"
            value={text}
            onValueChange={onTextChange}
            onFocus={() => onFocusChange(true)}
            onBlur={() => onFocusChange(false)}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                onLeave();
                return;
              }
              if (event.key !== "Enter" || event.shiftKey) return;
              // An Enter that ends a composed character is not for us.
              if (event.nativeEvent.isComposing) return;
              event.preventDefault();
              if (words !== "" && typeof email !== "string") setChecking(true);
            }}
          />
        </>
      )}
    </div>
  );
}
