import type { Bridge, EmailDetails, EmailReference } from "@heem/bridge";
import {
  Button,
  EmailRow,
  EmailSheet,
  LargeEmail,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import type { ReactNode } from "react";
import { conversationWhen } from "../chat/conversationDays";
import { emailWords, senderOf, subjectOf, useEmail } from "./useEmail";

/** What an email card can do outside itself. */
export type EmailCardActions = {
  /** The Copy code button, which the app brings. */
  copyCode: (email: EmailReference, large?: boolean) => ReactNode;
  onReply: (email: EmailReference, from: string, subject: string) => void;
};

/** What the opened email can do besides: in its sheet, or large in Chat. */
export type OpenedEmailActions = EmailCardActions & {
  notice?: ReactNode;
  onAsk: (email: EmailReference, from: string, subject: string) => void;
  onSummarise: (email: EmailReference) => void;
  /** Left out where there is no "Open in mail". */
  onOpenInMail?: (messageIdHeader: string | null) => void;
};

function openedEmail(
  kept: EmailDetails,
  email: EmailReference,
  {
    notice,
    copyCode,
    onReply,
    onAsk,
    onSummarise,
    onOpenInMail,
  }: OpenedEmailActions,
) {
  return {
    from:
      kept.from_display === kept.from_address
        ? undefined
        : kept.from_display || undefined,
    address: kept.from_address,
    subject: subjectOf(kept),
    text: kept.text,
    when:
      kept.sent_at === null
        ? undefined
        : conversationWhen(Number(kept.sent_at), Date.now()),
    attachmentCount: kept.attachment_count,
    copyCode: kept.has_login_code ? copyCode(email, true) : undefined,
    notice,
    onSummarise: () => onSummarise(email),
    onAsk: () => onAsk(email, senderOf(kept), subjectOf(kept)),
    onReply: () => onReply(email, senderOf(kept), subjectOf(kept)),
    onOpenInMail: onOpenInMail && (() => onOpenInMail(kept.message_id_header)),
  };
}

/**
 * `EmailCard(email_id)` in Chat: the row, which opens the sheet on a touch.
 * `large`: it was asked for, and shows the content of its sheet in its place.
 */
export function EmailCard({
  bridge,
  email,
  onOpen,
  large = false,
  ...actions
}: OpenedEmailActions & {
  bridge: Bridge;
  email: EmailReference;
  onOpen: (email: EmailReference) => void;
  large?: boolean;
}) {
  const { copyCode, onReply } = actions;
  const kept = useEmail(bridge, email);
  if (typeof kept === "string") return <EmailRow from={emailWords[kept]} />;
  if (large) return <LargeEmail {...openedEmail(kept, email, actions)} />;
  return (
    <EmailRow
      from={senderOf(kept)}
      subject={subjectOf(kept)}
      onOpen={() => onOpen(email)}
      actions={
        <>
          {kept.has_login_code ? copyCode(email) : null}
          <Button
            size="small"
            onClick={() => onReply(email, senderOf(kept), subjectOf(kept))}
          >
            Reply
          </Button>
        </>
      }
    />
  );
}

/** The opened email, over the whole screen. */
export function EmailSheetLayer({
  bridge,
  email,
  onClose,
  ...actions
}: OpenedEmailActions & {
  bridge: Bridge;
  email: EmailReference;
  onClose: () => void;
}) {
  const kept = useEmail(bridge, email);
  return (
    <SheetLayer onDismiss={onClose} className="fixed!">
      {typeof kept === "string" ? (
        <Sheet label="Email" title={emailWords[kept]} onClose={onClose} />
      ) : (
        <EmailSheet {...openedEmail(kept, email, actions)} onClose={onClose} />
      )}
    </SheetLayer>
  );
}
