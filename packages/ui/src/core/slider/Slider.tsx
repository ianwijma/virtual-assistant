import type { InputHTMLAttributes, ReactNode } from "react";
import { cx, useControlled } from "../shared/hooks";
import { normaliseValue, percentOf } from "./slider";

export type SliderProps = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "type" | "value" | "defaultValue" | "onChange" | "className" | "children"
> & {
  value?: number;
  defaultValue?: number;
  onValueChange?: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  /** An icon at the low end, such as speaker-slash. */
  lowIcon?: ReactNode;
  /** An icon at the high end, such as speaker-high. */
  highIcon?: ReactNode;
  /** Shows the value at the end. On by default. */
  showValue?: boolean;
  /** How the value reads at the end. The default is a percentage of the range. */
  format?: (value: number) => string;
  /** The line's own classes. The rest of the props go to the input. */
  className?: string;
};

// The track is thick, and the bar round it is always `control-h` tall, so the
// track can grow when pointed at and dragged and moves nothing round it.
// Compact is slimmer, because it is used with a mouse.
const line =
  "flex min-w-[0] items-center gap-3 " +
  "[--track-rest:calc(var(--control-h)-var(--s-2))] [--track-hover:calc(var(--control-h)-var(--s-1))] " +
  "[--track-drag:var(--control-h)] [--track-r:var(--r-sm)] " +
  "in-[.compact]:[--track-rest:var(--s-3)] in-[.compact]:[--track-hover:var(--s-4)] " +
  "in-[.compact]:[--track-drag:var(--s-5)] in-[.compact]:[--track-r:var(--r-xs)]";

// The input is the real control and sits over the bar, unseen: it brings the
// keyboard, the touch and the screen reader. Its thumb has no width, so that
// the value lines up with the fill.
const input =
  "absolute inset-[0] z-[1] m-[0] h-full w-full cursor-pointer appearance-none opacity-0 outline-hidden " +
  "[&::-webkit-slider-thumb]:size-[0] [&::-webkit-slider-thumb]:appearance-none " +
  "[&::-moz-range-thumb]:size-[0] [&::-moz-range-thumb]:border-[0]";

const track =
  "relative h-[var(--track-rest)] flex-1 overflow-hidden rounded-[var(--track-r)] " +
  "[transition:height_var(--t-fast)_var(--ease)] " +
  "outline-solid outline-transparent outline-focus outline-offset-focus " +
  "group-has-[:focus-visible]/bar:outline-accent " +
  "group-hover/bar:h-[var(--track-hover)] " +
  "group-active/bar:h-[var(--track-drag)] group-active/bar:[transition-timing-function:var(--spring)] " +
  "motion-reduce:group-hover/bar:h-[var(--track-rest)] motion-reduce:group-active/bar:h-[var(--track-rest)] " +
  "in-[.reduced-motion]:group-hover/bar:h-[var(--track-rest)] in-[.reduced-motion]:group-active/bar:h-[var(--track-rest)]";

const fill =
  "absolute inset-y-[0] left-[0] transition-colors duration-fast ease-standard";

/** Sets a number between two ends. A thick track fills with the accent. */
export function Slider({
  value,
  defaultValue,
  onValueChange,
  min = 0,
  max = 100,
  step = 1,
  lowIcon,
  highIcon,
  showValue = true,
  format = (shown) => `${Math.round(percentOf(shown, min, max))}%`,
  disabled,
  className,
  ...rest
}: SliderProps) {
  const [kept, setCurrent] = useControlled<number | undefined>(
    value,
    defaultValue,
    onValueChange as ((next: number | undefined) => void) | undefined,
  );
  // One number for the input, the fill and the words, as the native range has it.
  const current = normaliseValue(kept, min, max, step);
  const ends = "flex-none [&>svg]:size-icon-sm!";
  return (
    <div
      className={cx(line, disabled ? "text-text-3" : "text-text-2", className)}
    >
      {lowIcon ? <span className={ends}>{lowIcon}</span> : null}
      <div
        className={cx(
          "group/bar relative flex h-control min-w-[0] flex-1 touch-none select-none items-center",
          disabled && "pointer-events-none",
        )}
      >
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={current}
          disabled={disabled}
          aria-valuetext={format(current)}
          onChange={(event) => setCurrent(Number(event.target.value))}
          className={input}
          {...rest}
        />
        <div
          aria-hidden
          className={cx(
            track,
            disabled
              ? "bg-control"
              : "bg-control-hover [box-shadow:inset_0_0_0_1px_var(--line)]",
          )}
        >
          <div
            className={cx(
              fill,
              disabled
                ? "bg-text-3"
                : "bg-accent [box-shadow:inset_calc(var(--s-1)*-1)_0_0_color-mix(in_srgb,var(--accent)_55%,var(--on-accent))] " +
                    "group-hover/bar:bg-[color-mix(in_srgb,var(--accent)_90%,var(--text))] " +
                    "group-active/bar:bg-[color-mix(in_srgb,var(--accent)_80%,var(--text))]",
            )}
            style={{ width: `${percentOf(current, min, max)}%` }}
          />
        </div>
      </div>
      {highIcon ? <span className={ends}>{highIcon}</span> : null}
      {showValue ? (
        <span
          aria-hidden
          className="type-label min-w-[4ch] flex-none text-right tabular-nums"
        >
          {format(current)}
        </span>
      ) : null}
    </div>
  );
}
