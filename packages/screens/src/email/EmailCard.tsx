import type { Bridge, EmailReference } from "@heem/bridge";
import { Button, EmailRow, EmailSheet, Sheet, SheetLayer } from "@heem/ui";
import type { ReactNode } from "react";
import { conversationWhen } from "../chat/conversationDays";
import { emailWords, senderOf, subjectOf, useEmail } from "./useEmail";

/** What an email card can do outside itself. */
export type EmailCardActions = {
  /** The Copy code button, which the app brings. */
  copyCode: (email: EmailReference, large?: boolean) => ReactNode;
  onReply: (email: EmailReference, from: string, subject: string) => void;
};

/** `EmailCard(email_id)` in Chat: the row, which opens the sheet on a touch. */
export function EmailCard({
  bridge,
  email,
  onOpen,
  copyCode,
  onReply,
}: EmailCardActions & {
  bridge: Bridge;
  email: EmailReference;
  onOpen: (email: EmailReference) => void;
}) {
  const kept = useEmail(bridge, email);
  if (typeof kept === "string") return <EmailRow from={emailWords[kept]} />;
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
  notice,
  copyCode,
  onReply,
  onAsk,
  onSummarise,
  onOpenInMail,
  onClose,
}: EmailCardActions & {
  bridge: Bridge;
  email: EmailReference;
  notice?: ReactNode;
  onAsk: (email: EmailReference, from: string, subject: string) => void;
  onSummarise: (email: EmailReference) => void;
  /** Left out where there is no "Open in mail". */
  onOpenInMail?: (messageIdHeader: string | null) => void;
  onClose: () => void;
}) {
  const kept = useEmail(bridge, email);
  return (
    <SheetLayer onDismiss={onClose} className="fixed!">
      {typeof kept === "string" ? (
        <Sheet label="Email" title={emailWords[kept]} onClose={onClose} />
      ) : (
        <EmailSheet
          from={
            kept.from_display === kept.from_address
              ? undefined
              : kept.from_display || undefined
          }
          address={kept.from_address}
          subject={subjectOf(kept)}
          text={kept.text}
          when={
            kept.sent_at === null
              ? undefined
              : conversationWhen(Number(kept.sent_at), Date.now())
          }
          attachmentCount={kept.attachment_count}
          copyCode={kept.has_login_code ? copyCode(email, true) : undefined}
          notice={notice}
          onSummarise={() => onSummarise(email)}
          onAsk={() => onAsk(email, senderOf(kept), subjectOf(kept))}
          onReply={() => onReply(email, senderOf(kept), subjectOf(kept))}
          onOpenInMail={
            onOpenInMail && (() => onOpenInMail(kept.message_id_header))
          }
          onClose={onClose}
        />
      )}
    </SheetLayer>
  );
}
