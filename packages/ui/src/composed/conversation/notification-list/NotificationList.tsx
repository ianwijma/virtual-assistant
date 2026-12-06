import { Alarm } from "@heem/assets/icons";
import { Children, type HTMLAttributes, type ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { EmptyLine, Label } from "../../../core/label/Label";
import { List, Row, type RowProps, RowTime } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";
import { needYouLabel } from "./count";

// The widest the list is on a wide page: s-16 ten times, 640.
const listWidth = "max-w-[calc(var(--s-16)_*_10)]";

export type NotificationListProps = HTMLAttributes<HTMLDivElement> & {
  /** From 600 up the list is at most 640 wide. */
  wide?: boolean;
};

/** The three sections, one under another: Needs attention, Being worked on, Settled. */
export function NotificationList({
  wide,
  className,
  ...rest
}: NotificationListProps) {
  return (
    <div
      className={cx(
        "flex min-w-[0] flex-col gap-3",
        wide && `w-full ${listWidth}`,
        className,
      )}
      {...rest}
    />
  );
}

export type NotificationListHeadProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** The icon in its box, such as the house. */
  icon: ReactNode;
  /** "Overview" in the phone and tablet app, "Notifications" on the desktop. */
  title: ReactNode;
  /** How many items need the person. With none the chip is not there. */
  count?: number;
  /** The sentence under the title. */
  sentence?: ReactNode;
};

/** The head of the list from 600 up: icon, title, the chip that counts, one sentence. */
export function NotificationListHead({
  icon,
  title,
  count = 0,
  sentence,
  className,
  ...rest
}: NotificationListHeadProps) {
  const label = needYouLabel(count);
  return (
    <div
      className={cx("flex min-w-[0] items-start gap-4 pt-2 pb-3", className)}
      {...rest}
    >
      <IconBox large className="mt-1">
        {icon}
      </IconBox>
      <div className="flex min-w-[0] flex-1 flex-col gap-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h2 className="m-[0] min-w-[0] [overflow-wrap:anywhere] type-display text-text in-[.compact]:type-title">
            {title}
          </h2>
          {label ? <Chip kind="accent">{label}</Chip> : null}
        </div>
        {sentence ? (
          <p className="m-[0] max-w-[64ch] type-body text-text-2">{sentence}</p>
        ) : null}
      </div>
    </div>
  );
}

export type NotificationSectionProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** "Needs attention", "Being worked on" or "Settled". */
  title: ReactNode;
  /** Needs attention: a warning dot before the words. */
  attention?: boolean;
  /** The children are `NotificationDay` groups, not rows (Settled). */
  byDay?: boolean;
  /** The sentence of an empty section. */
  emptyText?: ReactNode;
};

/** One section: its label, then its cards, or one sentence when it is empty. */
export function NotificationSection({
  title,
  attention,
  byDay,
  emptyText = "Nothing needs you right now.",
  className,
  children,
  ...rest
}: NotificationSectionProps) {
  const empty = Children.toArray(children).length === 0;
  return (
    <div className={cx("flex min-w-[0] flex-col gap-1", className)} {...rest}>
      <Label
        icon={attention ? <Dot kind="warning" /> : undefined}
        className="px-1!"
      >
        {title}
      </Label>
      {empty ? (
        <EmptyLine className="px-1! py-2!">{emptyText}</EmptyLine>
      ) : byDay ? (
        children
      ) : (
        <List kind="float">{children}</List>
      )}
    </div>
  );
}

export type NotificationDayProps = HTMLAttributes<HTMLDivElement> & {
  /** "Today", "Yesterday", then the date, such as "Friday 27 November". */
  label: ReactNode;
};

/** A day of Settled: its word, then its dimmed cards. */
export function NotificationDay({
  label,
  className,
  children,
  ...rest
}: NotificationDayProps) {
  return (
    <div className={cx("flex flex-col gap-1", className)} {...rest}>
      <Label kind="day" className="px-1! pt-3!">
        {label}
      </Label>
      <List kind="float">{children}</List>
    </div>
  );
}

export type NotificationListQuietProps = HTMLAttributes<HTMLDivElement>;

/** When all three sections are empty: one sentence, centred in the list. */
export function NotificationListQuiet({
  className,
  children = "You are all caught up, and nothing is running.",
  ...rest
}: NotificationListQuietProps) {
  return (
    <div
      className={cx(
        "flex flex-1 items-center justify-center p-6 text-center",
        className,
      )}
      {...rest}
    >
      <EmptyLine className="max-w-[34ch] p-[0]">{children}</EmptyLine>
    </div>
  );
}

export type NotificationItemProps = Omit<RowProps, "float" | "fresh"> & {
  /** A new notification: the soft accent and the chip "New" at the end. */
  fresh?: boolean;
  /** From 600 up the items are plain cards on a plain page; on a narrow screen glass. */
  plain?: boolean;
};

/**
 * One item of the list: the core card row. A snoozed or settled item is
 * `dimmed`. Its end is a time, a Stop or Pause button or the answer buttons.
 */
export function NotificationItem({
  fresh,
  plain,
  end,
  className,
  ...rest
}: NotificationItemProps) {
  const ends = fresh ? (
    <>
      {end}
      <Chip kind="accent">New</Chip>
    </>
  ) : (
    end
  );
  if (!plain) {
    return (
      <Row float fresh={fresh} end={ends} className={className} {...rest} />
    );
  }
  return (
    <div
      className={cx(
        "overflow-hidden rounded-lg border border-line border-solid bg-control",
        fresh &&
          "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)]",
      )}
    >
      <Row end={ends} className={cx("px-3!", className)} {...rest} />
    </div>
  );
}

export type SnoozedLineProps = {
  /** One word for the kind of thing: "Reminder", "Email" or "Question". */
  kind: string;
  /** The time, in the person's own clock format, such as "8:00". */
  until: string;
};

/** The second line of a snoozed item: the small alarm, "Reminder snoozed until 8:00". */
export function SnoozedLine({ kind, until }: SnoozedLineProps) {
  return (
    <span className="flex items-center gap-1">
      <Icon
        icon={Alarm}
        style={{ width: "var(--s-3)", height: "var(--s-3)" }}
      />
      <span className="min-w-[0] truncate">{`${kind} snoozed until ${until}`}</span>
    </span>
  );
}

export type RefusedChangeProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** The kind of the change, as an icon. */
  icon: ReactNode;
  /** What was not changed, such as "Milk". */
  thing: string;
  /** Who changed it first, such as "Sam". */
  person: string;
  time?: ReactNode;
  /** The person's own value. */
  yours: ReactNode;
  /** The value that stands. */
  stands: ReactNode;
  onKeep?: () => void;
  onUseMine?: () => void;
  /** From 600 up it is a plain card; on a narrow screen glass. */
  plain?: boolean;
};

/** A refused change: a large card in Needs attention that shows both values and two buttons. */
export function RefusedChange({
  icon,
  thing,
  person,
  time,
  yours,
  stands,
  onKeep,
  onUseMine,
  plain,
  className,
  ...rest
}: RefusedChangeProps) {
  const body = (
    <>
      <div className="flex min-w-[0] items-center gap-2">
        <span className="flex flex-none text-text-2">{icon}</span>
        <span className="type-body-strong min-w-[0] flex-1 truncate">
          {thing} was not changed
        </span>
        {time ? <RowTime className="flex-none">{time}</RowTime> : null}
      </div>
      <span className="type-label text-text-2">
        {person} changed it first, so {person}’s value stands.
      </span>
      <div className="grid grid-cols-2 gap-2">
        <Value word="Yours">{yours}</Value>
        <Value word="Stands">{stands}</Value>
      </div>
      <div className="flex flex-wrap gap-2">
        <Button kind="primary" onClick={onKeep}>
          Keep {person}’s
        </Button>
        <Button onClick={onUseMine}>Use mine</Button>
      </div>
    </>
  );
  const shared = "flex min-w-[0] flex-col gap-3 p-4";
  if (plain) {
    return (
      <div
        className={cx(
          shared,
          "rounded-lg border border-line border-solid bg-control",
          className,
        )}
        {...rest}
      >
        {body}
      </div>
    );
  }
  return (
    <Glass className={cx(shared, className)} {...rest}>
      {body}
    </Glass>
  );
}

function Value({ word, children }: { word: string; children: ReactNode }) {
  return (
    <div className="flex min-w-[0] flex-col gap-[2px] rounded-md bg-control px-3 py-2 in-[[data-glass]]:bg-glass-solid">
      <span className="type-caption tracking-[.04em] text-text-2 uppercase">
        {word}
      </span>
      <span className="type-body-strong text-text">{children}</span>
    </div>
  );
}
