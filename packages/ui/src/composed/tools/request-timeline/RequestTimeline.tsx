import { Sparkle } from "@heem/assets/icons";
import type { CSSProperties, HTMLAttributes, ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { EmptyLine } from "../../../core/label/Label";
import {
  Bar,
  type TimingPart,
  TimingStrip,
} from "../../../core/progress/Progress";
import { Row, type RowProps } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Surface } from "../../../core/surface/Surface";
import {
  axisTicks,
  barPlace,
  formatMilliseconds,
  type RequestStep,
  slowestStepIndex,
} from "./request-timeline";

export type { RequestStep } from "./request-timeline";

/** How a request ended, when it did not simply take a time. */
export type RequestState = "failed" | "running";

export type RequestRowProps = Omit<
  RowProps,
  | "title"
  | "description"
  | "leading"
  | "end"
  | "inline"
  | "float"
  | "entering"
  | "fresh"
  | "danger"
  | "dimmed"
  | "disabled"
> & {
  /** When it began, such as "09:41". */
  time: string;
  /** The person, or the device when nobody is known. */
  who: string;
  /** What was asked, one line. */
  asked: string;
  /** What was answered, one line under it. */
  reply?: string;
  /** How long it took, such as "1.42 s". Left out while it runs or when it failed. */
  total?: string;
  /** Failed, or still running. */
  state?: RequestState;
  /** A screen was composed: the sparkle after the name. */
  composed?: boolean;
  /** One part for each step, as wide as its time; the slowest has the tone `slowest`. */
  parts: TimingPart[];
  /** How long this request is against the longest in the list, 0 to 1. */
  share: number;
};

// The last step of a failed request is in danger; the one still running ends open.
const failedEnd = "[&>i:last-child]:bg-danger!";
const openEnd =
  "[&>i:last-child]:[background:repeating-linear-gradient(90deg,var(--accent)_0_2px,transparent_2px_4px)]!";

/**
 * The row of one request in the list: when, who and how long it took, what was
 * asked, and a thin strip of its steps. It is a list column item with a third line.
 */
export function RequestRow({
  time,
  who,
  asked,
  reply,
  total,
  state,
  composed,
  parts,
  share,
  selected,
  ...rest
}: RequestRowProps) {
  const sharePercent = `${share * 100}%`;
  return (
    <Row
      selected={selected}
      className="items-start"
      title={
        <span className="flex min-w-[0] items-baseline gap-2">
          <span className="type-mono flex-none text-text-2">{time}</span>
          <span className="type-body-strong min-w-[0] flex-1 overflow-hidden text-ellipsis whitespace-nowrap text-text">
            {who}
          </span>
          {composed ? (
            <span
              title="Composed a screen"
              className="flex flex-none self-center text-accent-text [&>svg]:size-icon-sm!"
            >
              <Sparkle aria-label="Composed a screen" />
            </span>
          ) : null}
          {state === "failed" ? (
            <span className="type-label flex-none whitespace-nowrap text-danger [font-weight:600]!">
              Failed
            </span>
          ) : state === "running" ? (
            <span className="type-label inline-flex flex-none items-center gap-1 whitespace-nowrap text-text-2 [font-weight:600]!">
              <Dot className="text-accent" />
              Running
            </span>
          ) : (
            <span
              className={cx(
                "type-mono flex-none text-text-2 tabular-nums",
                selected && "text-text",
              )}
            >
              {total}
            </span>
          )}
        </span>
      }
      description={
        <span className="flex flex-col gap-[2px] pt-[2px]">
          <span
            className={cx(
              "overflow-hidden text-ellipsis",
              reply && "text-text",
            )}
          >
            {asked}
          </span>
          {reply ? (
            <span className="overflow-hidden text-ellipsis">{reply}</span>
          ) : null}
          <TimingStrip
            parts={parts}
            className={cx(
              "mt-1 min-w-8",
              state === "failed" && failedEnd,
              state === "running" && openEnd,
            )}
            style={{ width: sharePercent }}
          />
        </span>
      }
      {...rest}
    />
  );
}

/** The sentence of a list with no requests. */
export function RequestListEmpty({ children }: { children: ReactNode }) {
  return (
    <div className="p-3">
      <EmptyLine>{children}</EmptyLine>
    </div>
  );
}

export type RequestFact = {
  label: string;
  value: ReactNode;
  /** The value in mono, as the total is. */
  mono?: boolean;
  /** The value in the danger colour, for a failed result. */
  failed?: boolean;
};

export type RequestPageStep = RequestStep & {
  /** A line under the bar: an icon, then words, then maybe a link. */
  note?: ReactNode;
  /** The icon before the note. */
  noteIcon?: ReactNode;
  /** The note says what went wrong. */
  noteFailed?: boolean;
};

export type RequestPageProps = HTMLAttributes<HTMLDivElement> & {
  /** The page head (an icon, the path, the title and the sentence): another part's. */
  head: ReactNode;
  /** The summary line above the bars. */
  facts: RequestFact[];
  /** The steps, in order. */
  steps: RequestPageStep[];
  /** How long the whole request took, in milliseconds. It sets the line of time. */
  total: number;
};

function Fact({ label, value, mono, failed }: RequestFact) {
  return (
    <div className="flex min-w-[0] flex-col gap-[2px]">
      <span className="type-caption tracking-[.04em] text-text-2 uppercase">
        {label}
      </span>
      <span
        className={cx(
          mono
            ? "type-mono text-[13px] [font-weight:600]!"
            : "type-body-strong",
          failed ? "text-danger" : "text-text",
        )}
      >
        {value}
      </span>
    </div>
  );
}

// The core bar, with the fill in the step's ground.
const fills = {
  plain: "[&>i]:min-w-[2px] [&>i]:bg-text/28",
  slow: "[&>i]:min-w-[2px] [&>i]:bg-accent",
  failed: "[&>i]:min-w-[2px] [&>i]:bg-danger",
};

function Step({
  step,
  total,
  slow,
}: {
  step: RequestPageStep;
  total: number;
  slow: boolean;
}) {
  const { from, value } = barPlace(step, total);
  const tone = step.failed ? "failed" : slow ? "slow" : "plain";
  return (
    <div className="relative flex min-w-[0] flex-col gap-1">
      <div className="flex min-w-[0] items-baseline gap-2">
        <span className="type-label min-w-[0] flex-initial overflow-hidden text-ellipsis whitespace-nowrap text-text">
          {step.name}
        </span>
        {step.tool ? (
          <span className="type-mono min-w-[0] flex-initial overflow-hidden rounded-xs bg-control px-1 text-ellipsis whitespace-nowrap text-text-2">
            {step.tool}
          </span>
        ) : null}
        <span
          className={cx(
            "type-mono ml-auto flex-none whitespace-nowrap tabular-nums",
            tone === "plain" && "text-text-2",
            tone === "slow" && "text-text [font-weight:600]!",
            tone === "failed" && "text-danger [font-weight:600]!",
          )}
        >
          {step.failed
            ? `Failed after ${formatMilliseconds(step.duration)}`
            : formatMilliseconds(step.duration)}
        </span>
      </div>
      <Bar
        value={value}
        from={from}
        label={step.name}
        className={fills[tone]}
      />
      {step.note ? (
        <span
          className={cx(
            "type-label flex min-w-[0] flex-wrap items-center gap-2",
            step.noteFailed ? "text-danger" : "text-text-2",
          )}
        >
          <span
            className={cx(
              "flex flex-none [&>svg]:size-icon-sm!",
              step.noteFailed ? "text-danger" : "text-accent-text",
            )}
          >
            {step.noteIcon}
          </span>
          {step.note}
        </span>
      ) : null}
    </div>
  );
}

/**
 * The page of one request: a summary line, then every step as a bar on one
 * line of time, the slowest in the accent. The head is a slot.
 */
export function RequestPage({
  head,
  facts,
  steps,
  total,
  className,
  ...rest
}: RequestPageProps) {
  const slowest = slowestStepIndex(steps);
  const ticks = axisTicks(total);
  const tickPlace = (at: number): CSSProperties => ({ left: `${at}%` });
  return (
    <Surface
      className={cx(
        "flex min-w-[0] flex-col gap-3 overflow-hidden rounded-lg p-4",
        className,
      )}
      {...rest}
    >
      {head}
      <div className="flex flex-wrap gap-x-6 gap-y-2">
        {facts.map((fact) => (
          <Fact key={fact.label} {...fact} />
        ))}
      </div>
      <div className="relative mt-1 flex flex-col gap-3 pt-5">
        <div aria-hidden className="absolute inset-x-[0] top-[0] h-4">
          {ticks.map((tick, place) => (
            <span
              key={tick.label}
              style={tickPlace(tick.at)}
              className={cx(
                "type-caption absolute whitespace-nowrap font-[family-name:var(--font-mono)] text-text-3",
                place === 0
                  ? ""
                  : tick.at === 100
                    ? "-translate-x-full"
                    : "-translate-x-1/2",
              )}
            >
              {tick.label}
            </span>
          ))}
        </div>
        <div
          aria-hidden
          className="pointer-events-none absolute inset-x-[0] top-5 bottom-[0]"
        >
          {ticks.map((tick) => (
            <i
              key={tick.label}
              style={tickPlace(tick.at)}
              className="absolute inset-y-[0] block w-px bg-line"
            />
          ))}
        </div>
        {steps.map((step, place) => (
          <Step
            // A tool can be used more than once.
            key={`${step.name} ${step.tool ?? ""} ${step.start}`}
            step={step}
            total={total}
            slow={place === slowest}
          />
        ))}
      </div>
    </Surface>
  );
}

/** The page when no request is chosen: one sentence in the middle. */
export function RequestPageEmpty({
  children,
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement>) {
  return (
    <Surface
      className={cx(
        "flex min-w-[0] flex-1 flex-col items-center justify-center rounded-lg p-6 text-center",
        className,
      )}
      {...rest}
    >
      <EmptyLine className="max-w-[32ch] p-[0px]">{children}</EmptyLine>
    </Surface>
  );
}
