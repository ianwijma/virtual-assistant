import {
  ArrowBendUpLeft,
  ArrowSquareOut,
  CaretDown,
  CaretUp,
  ChatCircle,
  EnvelopeSimple,
  Paperclip,
  Sparkle,
} from "@heem/assets/icons";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { List, Row, RowChevron } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { LargeCard } from "../../frames/card/Card";
import { Sheet } from "../../frames/sheet/Sheet";
import { SenderAddress } from "./SenderAddress";

export type EmailRowProps = {
  /** The sender leads. */
  from: ReactNode;
  subject?: ReactNode;
  /** The buttons at the end: Copy code, then Reply. */
  actions?: ReactNode;
  /** A touch on the row. Left out, the row cannot be touched. */
  onOpen?: () => void;
};

/** One email as a floating row (see components.md, "Email card"). */
export function EmailRow({ from, subject, actions, onOpen }: EmailRowProps) {
  return (
    <Row
      float
      leading={<Icon icon={EnvelopeSimple} />}
      title={from}
      description={subject}
      end={actions}
      onClick={onOpen}
    />
  );
}

// The email's own words. React puts them in as text, never as markup, so
// nothing in them acts or loads.
function MailText({ text }: { text: string }) {
  const box = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  // Show more is offered only for a text that does not fit in four lines.
  useLayoutEffect(() => {
    const element = box.current;
    if (element && !open && text !== "") {
      setCut(element.scrollHeight > element.clientHeight + 1);
    }
  }, [text, open]);
  return (
    <>
      <div className="flex-none rounded-md border border-line border-solid bg-control p-3">
        <div
          ref={box}
          className={cx(
            "type-body whitespace-pre-line text-text [overflow-wrap:anywhere]",
            !open && "line-clamp-4",
          )}
        >
          {text}
        </div>
      </div>
      {cut || open ? (
        <Button
          kind="quiet"
          size="small"
          className="self-start"
          icon={<Icon icon={open ? CaretUp : CaretDown} small />}
          onClick={() => setOpen((shown) => !shown)}
        >
          {open ? "Show less" : "Show more"}
        </Button>
      ) : null}
    </>
  );
}

export type EmailSheetProps = {
  /** The sender's name. Left out when they gave none. */
  from?: string;
  /** The real From address. */
  address: string;
  subject: string;
  text: string;
  /** When it was sent, as it is shown. */
  when?: string;
  attachmentCount: number;
  /** The large Copy code button, when the email holds a code. */
  copyCode?: ReactNode;
  /** A short notice, such as after a failed action. */
  notice?: ReactNode;
  onSummarise: () => void;
  onAsk: () => void;
  onReply: () => void;
  /** Left out where there is no "Open in mail". */
  onOpenInMail?: () => void;
  onClose: () => void;
};

function Action({
  icon,
  label,
  onClick,
}: {
  icon: typeof Sparkle;
  label: string;
  onClick: () => void;
}) {
  return (
    <Row
      leading={<Icon icon={icon} />}
      title={label}
      end={<RowChevron />}
      onClick={onClick}
    />
  );
}

/** Who sent it, at the head of the opened email. */
function Sender({ from, address }: Pick<EmailSheetProps, "from" | "address">) {
  return (
    <span className="flex min-w-[0] flex-1 flex-col">
      {from ? <span className="truncate">{from}</span> : null}
      <SenderAddress
        address={address}
        className={from ? "type-label text-text-2" : undefined}
      />
    </span>
  );
}

/** The opened email: the sender leads, the subject is its title. */
export function EmailSheet({ onClose, ...email }: EmailSheetProps) {
  const { from, address, when } = email;
  return (
    <Sheet
      label={`Email from ${from ?? address}`}
      onClose={onClose}
      title={
        <>
          <Icon icon={EnvelopeSimple} />
          <Sender from={from} address={address} />
          {when ? (
            <span className="type-caption text-text-2">{when}</span>
          ) : null}
        </>
      }
    >
      <EmailContent {...email} />
    </Sheet>
  );
}

/** An email that was asked for, large in its place: its sheet without the X. */
export function LargeEmail(email: Omit<EmailSheetProps, "onClose">) {
  return (
    <LargeCard
      plain
      icon={<Icon icon={EnvelopeSimple} />}
      title={<Sender from={email.from} address={email.address} />}
      time={email.when}
    >
      <EmailContent {...email} />
    </LargeCard>
  );
}

function EmailContent({
  subject,
  text,
  attachmentCount,
  copyCode,
  notice,
  onSummarise,
  onAsk,
  onReply,
  onOpenInMail,
}: Omit<EmailSheetProps, "onClose">) {
  return (
    <>
      {notice}
      <h2 className="type-heading m-[0] [overflow-wrap:anywhere]">{subject}</h2>
      <MailText text={text} />
      {attachmentCount > 0 ? (
        <Chip className="flex-none self-start">
          <Icon icon={Paperclip} small />
          This email has {attachmentCount}{" "}
          {attachmentCount === 1 ? "attachment" : "attachments"}
        </Chip>
      ) : null}
      {copyCode ?? (
        <Button kind="primary" size="large" block onClick={onReply}>
          Reply
        </Button>
      )}
      <List kind="inset" className="flex-none">
        <Action icon={Sparkle} label="Summarise" onClick={onSummarise} />
        <Action icon={ChatCircle} label="Ask a question" onClick={onAsk} />
        {copyCode ? (
          <Action icon={ArrowBendUpLeft} label="Reply" onClick={onReply} />
        ) : null}
        {onOpenInMail ? (
          <Action
            icon={ArrowSquareOut}
            label="Open in mail"
            onClick={onOpenInMail}
          />
        ) : null}
      </List>
    </>
  );
}
