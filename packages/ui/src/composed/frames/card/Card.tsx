import { CloudSlash } from "@heem/assets/icons";
import type { ReactNode } from "react";
import { Icon } from "../../../core/icon/Icon";
import { Row, type RowProps, RowTime } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";

export type CardProps = Omit<RowProps, "float" | "inline"> & {
  /** Inside a glass column: the ground of a control with a hairline, no glass of its own. */
  plain?: boolean;
  /** In a chat: on the plain surface, at most 80% of the width, like a bubble. */
  inChat?: boolean;
  /** A touch has lifted it into a sheet: only a faint outline stays. */
  lifted?: boolean;
  /** The change is kept on the device: the second line is the mark. */
  waiting?: boolean;
};

// No glass of its own: the ground of a control on the glass column.
const plainGround =
  "border-line! bg-control! shadow-none! backdrop-filter-none! hover:bg-control-hover!";
const plainFresh =
  "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)]!";
// In a chat the plain surface lies under it, as under a bubble.
const chatGround =
  "max-w-[80%] border-line! [background:var(--surface-tint),var(--surface)]! shadow-none! backdrop-filter-none!";
// The outline is a little stronger than a hairline, since the dim layer lies over it.
const liftedGround =
  "border-text-3! bg-transparent! shadow-none! backdrop-filter-none! [&>*]:opacity-0";

/** A small crossed cloud and "Waiting to send", in place of the second line. */
function WaitingMark() {
  return (
    <span className="flex items-center gap-1">
      <Icon icon={CloudSlash} className="size-3!" />
      Waiting to send
    </span>
  );
}

/**
 * The closed row for one thing: a timer, a notification, a list, a question.
 * It is the core floating row; the card adds what the row lacks.
 */
export function Card({
  plain,
  inChat,
  lifted,
  waiting,
  fresh,
  description,
  className,
  ...rest
}: CardProps) {
  return (
    <Row
      float
      fresh={fresh && !plain && !inChat}
      description={waiting ? <WaitingMark /> : description}
      className={cx(
        // The focus ring is drawn on the row's button: it takes the card's corner.
        "[&>button]:rounded-[inherit]",
        plain && plainGround,
        plain && fresh && plainFresh,
        inChat && chatGround,
        lifted && liftedGround,
        className,
      )}
      // A card in a chat lies on the plain surface, not on glass.
      {...(inChat ? { "data-glass": undefined, "data-surface": "" } : {})}
      {...rest}
    />
  );
}

export type LargeCardProps = {
  /** The icon before the title. */
  icon?: ReactNode;
  title: ReactNode;
  /** At the end of the head, such as "now". */
  time?: ReactNode;
  /** The big number, such as a timer's time. */
  number?: ReactNode;
  /** In a glass column: the plain ground of the column. */
  plain?: boolean;
  /** New: the soft accent over the ground. */
  fresh?: boolean;
  className?: string;
  /** The buttons, or a list of ticks. */
  children?: ReactNode;
};

/**
 * A card that was asked for, large in place: the content of its sheet, drawn
 * where the card was. Nothing is dimmed and nothing is modal.
 */
export function LargeCard({
  icon,
  title,
  time,
  number,
  plain,
  fresh,
  className,
  children,
}: LargeCardProps) {
  const accentOver = "var(--accent-soft)";
  const body = (
    <>
      <div className="flex min-w-[0] items-center gap-2">
        {icon ? <span className="flex text-text-2">{icon}</span> : null}
        <span className="type-body-strong min-w-[0] flex-1 overflow-hidden text-ellipsis whitespace-nowrap">
          {title}
        </span>
        {time ? <RowTime>{time}</RowTime> : null}
      </div>
      {number ? (
        <div className="type-display tracking-[-.02em] tabular-nums">
          {number}
        </div>
      ) : null}
      {children}
    </>
  );
  const classes = cx("flex flex-col gap-3 rounded-lg p-4", className);
  if (plain) {
    return (
      <div
        className={cx(
          classes,
          "border border-solid border-line shadow-none",
          // The column's plain ground, with the soft tint when it is new.
          fresh
            ? "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)]"
            : "bg-control",
        )}
      >
        {body}
      </div>
    );
  }
  return (
    <Glass
      className={classes}
      style={{
        // The soft tint of the accent over the glass.
        background: `linear-gradient(${accentOver}, ${accentOver}), var(--glass)`,
      }}
    >
      {body}
    </Glass>
  );
}
