import {
  Fragment,
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
} from "react";
import { EmptyLine, Label } from "../../../core/label/Label";
import { cx } from "../../../core/shared/hooks";
import {
  emptyDayLine,
  type TimelineDayRow,
  type TimelineItemRow,
  type TimelineNowRow,
  type TimelineRow,
} from "./timeline";

// Three columns: the time, the rail, the card.
const columns =
  "grid min-w-[0] [--tl-t:calc(var(--s-10)+var(--s-1))] grid-cols-[var(--tl-t)_var(--s-4)_minmax(0,1fr)] items-stretch gap-x-1";

// The rail: one line through the whole row.
const railLine =
  "relative before:absolute before:top-[0] before:bottom-[0] before:left-[calc(50%-1px)] before:border-0 before:border-l-2 before:border-[color-mix(in_srgb,var(--text-3)_55%,transparent)]";
const railComing =
  "before:border-dashed before:border-accent before:opacity-60";
// The line starts at the dot at the top of the stream, and stops at it at the foot.
const railFirst = "before:top-[calc((var(--row-h)-var(--s-2))/2)]";
const railLast =
  "before:bottom-auto before:h-[calc((var(--row-h)+var(--s-2))/2)]";

const timeText =
  "type-caption tracking-[0]! whitespace-nowrap text-right text-text-2 normal-case tabular-nums";
// The time is centred on the first line of the card.
const timeOnCard = "pt-[calc((var(--row-h)-var(--s-4))/2)]";

const dotBase =
  "absolute left-[calc(50%-var(--s-1))] size-2 rounded-full bg-text-3 top-[calc((var(--row-h)-var(--s-2))/2)]";
const dotComing = "bg-glass-solid! shadow-[inset_0_0_0_2px_var(--accent)]";

const dayLabel = "col-start-3 px-1! pt-3! pb-2!";

function ItemRow({
  row,
  first,
  last,
}: {
  row: TimelineItemRow;
  first: boolean;
  last: boolean;
}) {
  const coming = row.when === "coming";
  return (
    <div className={cx(columns, last ? "pb-[0]" : "pb-2")}>
      <span className={cx(timeText, timeOnCard)}>{row.time}</span>
      <span
        className={cx(
          railLine,
          coming && railComing,
          first && railFirst,
          last && railLast,
        )}
      >
        <span className={cx(dotBase, coming && dotComing)} />
      </span>
      <div
        className={cx("min-w-[0]", !coming && !row.waiting && "opacity-[.55]")}
      >
        {row.card}
      </div>
    </div>
  );
}

function NowRow({
  row,
  nowRef,
  nowOffsetTop,
}: {
  row: TimelineNowRow;
  nowRef: RefObject<HTMLDivElement | null>;
  nowOffsetTop: string;
}) {
  const card = row.running !== undefined && row.running !== null;
  return (
    <div
      ref={nowRef}
      style={{ scrollMarginTop: nowOffsetTop }}
      className={cx(columns, "pt-1", card ? "items-start pb-2" : "pb-3")}
    >
      <span
        className={cx(
          timeText,
          "text-accent-text! [font-weight:700]",
          card ? cx("self-start", timeOnCard) : "self-center",
        )}
      >
        Now
      </span>
      <span
        className={cx(
          railLine,
          "self-stretch before:border-accent before:opacity-60",
        )}
      >
        <span
          className={cx(
            "absolute left-[calc(50%-var(--s-3)/2)] size-3 rounded-full bg-accent shadow-[0_0_0_var(--s-1)_var(--accent-soft)]",
            card
              ? "top-[calc((var(--row-h)-var(--s-3))/2)]"
              : "top-[calc(50%-var(--s-3)/2)]",
          )}
        />
      </span>
      {card ? (
        <div className="min-w-[0]">{row.running}</div>
      ) : (
        <span className="h-[2px] self-center rounded-full bg-[linear-gradient(to_right,var(--accent),transparent)] opacity-60" />
      )}
    </div>
  );
}

function DayRow({ row, first }: { row: TimelineDayRow; first: boolean }) {
  return (
    <div className={columns}>
      <span />
      <span className={first ? "relative" : railLine} />
      <Label kind="day" className={dayLabel}>
        {row.label}
      </Label>
    </div>
  );
}

function EmptyRow({ children }: { children: ReactNode }) {
  return (
    <div className={columns}>
      <span />
      <span className={cx(railLine, "before:opacity-50")} />
      <EmptyLine className="col-start-3 px-1! py-2!">{children}</EmptyLine>
    </div>
  );
}

export type TimelineProps = {
  /**
   * The stream, newest first: the furthest thing to come at the top, then
   * what is coming, the Now mark, then what happened, down to the oldest.
   * A day label sits among the rows where a day begins.
   */
  rows: TimelineRow[];
  /** Say the sentence of an empty day under Now. On by default. */
  showEmptyLine?: boolean;
  /**
   * Open scrolled to the Now mark: when the timeline sits in a scrolling
   * box, the box is scrolled so that Now is at its top, below the floating top bar. On by default.
   */
  openAtNow?: boolean;
  /**
   * How far below the top of the scrolling box Now lands, as a CSS length:
   * a floating top bar's gap, its height, and a gap. 0 by default, for a
   * timeline with no bar over it.
   */
  nowOffsetTop?: string;
  className?: string;
};

/** The nearest ancestor that scrolls up and down, or null. */
function scrollingParent(from: HTMLElement): HTMLElement | null {
  for (let at = from.parentElement; at; at = at.parentElement) {
    const { overflowY } = getComputedStyle(at);
    if (
      (overflowY === "auto" || overflowY === "scroll") &&
      at.scrollHeight > at.clientHeight
    ) {
      return at;
    }
  }
  return null;
}

/**
 * The rail with the times at its left. What is coming is above the Now
 * mark, at full strength; what happened is below it, dimmed. The cards are
 * the caller's. On an empty day the Now mark stays, with one sentence
 * under it.
 */
export function Timeline({
  rows,
  showEmptyLine = true,
  openAtNow = true,
  nowOffsetTop = "0px",
  className,
}: TimelineProps) {
  const nowRef = useRef<HTMLDivElement | null>(null);
  // Only on mount: later changes to the rows leave the scroll place alone.
  useEffect(() => {
    const now = nowRef.current;
    if (!openAtNow || !now) return;
    const box = scrollingParent(now);
    if (!box) return;
    const margin = Number.parseFloat(getComputedStyle(now).scrollMarginTop);
    box.scrollTop +=
      now.getBoundingClientRect().top -
      box.getBoundingClientRect().top -
      (Number.isNaN(margin) ? 0 : margin);
  }, []);
  const empty = showEmptyLine ? emptyDayLine(rows) : null;
  const firstItemAt = rows.findIndex((row) => row.type !== "day");
  return (
    <div className={cx("flex min-w-[0] flex-col", className)}>
      {rows.map((row, at) => (
        <Fragment key={row.id}>
          {row.type === "item" ? (
            <ItemRow
              row={row}
              first={at === firstItemAt}
              last={at === rows.length - 1}
            />
          ) : row.type === "now" ? (
            <NowRow row={row} nowRef={nowRef} nowOffsetTop={nowOffsetTop} />
          ) : (
            <DayRow row={row} first={at === 0} />
          )}
          {row.type === "now" && empty ? <EmptyRow>{empty}</EmptyRow> : null}
        </Fragment>
      ))}
    </div>
  );
}
