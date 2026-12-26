import type { Bridge } from "@heem/bridge";
import { emailWords, useEmail } from "@heem/screens";
import { Banner, Button, Field, SenderAddress, Surface } from "@heem/ui";
import { useEffect, useId, useRef, useState } from "react";
import {
  earlierSentWords,
  emailReplies,
  hasReplyNowWords,
  outcomeWords,
  useHeldReply,
} from "./emailReplies";

/** Said on every device when nobody knows whether an earlier reply went out. */
const maybeSentWords =
  "A reply to this email may already have been sent. No copy in the mailbox does not mean that it was not.";

export type EmailReplyProps = {
  bridge: Bridge;
  notificationId: string;
  /** The connection to the server is open. */
  signedIn: boolean;
  /** The server does not know whether an earlier reply went out. */
  mayHaveGoneOut: boolean;
  /** The notification is answered, by this person or somebody else. */
  hasAnswer: boolean;
  text: string;
  onTextChange: (text: string) => void;
  onFocusChange: (focused: boolean) => void;
  /** Esc in the field. */
  onLeave: () => void;
};

/** An address on a line of its own, never cut, with hidden characters shown. */
function AddressLine({ word, address }: { word: string; address: string }) {
  return (
    <div className="type-caption flex min-w-[0] items-baseline gap-1 text-text-2">
      <span aria-hidden className="flex-none">
        {word}
      </span>
      <SenderAddress address={address} label={word} />
    </div>
  );
}

/**
 * A reply to an email in the person's own words (decision 2311). Enter shows
 * the addresses, the subject and the text once more; only Send sends them.
 */
export function EmailReply({
  bridge,
  notificationId,
  signedIn,
  mayHaveGoneOut,
  hasAnswer,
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
  const titleId = useId();
  const mailId = useId();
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

  const problem =
    held === undefined || held.state === "waiting"
      ? undefined
      : held.state === "sent"
        ? earlierSentWords
        : held.state === "unknown" && hasAnswer
          ? undefined
          : outcomeWords[held.state];
  const notice =
    held?.state === "unknown" && hasAnswer ? (
      <Banner kind="neutral" className="mb-3 rounded-md">
        {hasReplyNowWords}
      </Banner>
    ) : problem && !shownForCheck ? (
      <Banner kind="error" className="mb-3 rounded-md">
        {problem}
      </Banner>
    ) : mayHaveGoneOut && !waiting ? (
      <Banner kind="warning" className="mb-3 rounded-md">
        {maybeSentWords}
      </Banner>
    ) : null;

  const mail =
    typeof email === "string" ? (
      <div className="type-caption text-text-2">{emailWords[email]}</div>
    ) : (
      <>
        <AddressLine word="To" address={email.reply_address} />
        <AddressLine word="From" address={email.mailbox_address} />
        <div className="type-caption break-words text-text-2">
          Subject <bdi>{email.reply_subject}</bdi>
        </div>
      </>
    );

  return (
    <div ref={part}>
      {notice}
      {shownForCheck ? (
        // biome-ignore lint/a11y/useSemanticElements: a fieldset draws a border and is for the fields of a form
        <div
          role="group"
          aria-labelledby={titleId}
          aria-describedby={mailId}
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
            <div id={titleId} className="type-heading text-text">
              Send this email?
            </div>
            <div id={mailId} className="flex min-w-[0] flex-col gap-1">
              {mail}
              <p className="type-body m-[0] mt-1 whitespace-pre-wrap break-words text-text">
                {words}
              </p>
            </div>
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
          <div className="mb-2 flex min-w-[0] flex-col gap-1">{mail}</div>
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
