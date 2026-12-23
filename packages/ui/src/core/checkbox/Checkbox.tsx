import { Check } from "@heem/assets/icons";
import type { InputHTMLAttributes, ReactNode } from "react";
import { cx } from "../shared/hooks";

export type CheckboxProps = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "type" | "children"
> & {
  /** The words of the item. They are struck through when it is done. */
  children?: ReactNode;
};

// The line is one touch target. The input is hidden but real, so the line
// works with keyboard and screen reader; the tick and the words follow it
// with `peer-*`. The ring goes round the tick, not the line. Relative: the
// hidden input stays in its line, also where the line scrolls.
const line =
  "group/check relative flex min-h-control min-w-[0] cursor-pointer select-none items-center gap-3 type-body text-text " +
  "has-[:disabled]:pointer-events-none has-[:disabled]:text-text-3";

const tick =
  "grid size-icon flex-none place-items-center rounded-full border-solid border-[length:var(--focus-ring)] border-text-3 bg-transparent text-on-accent " +
  "[transition:background-color_var(--t-fast)_var(--ease),border-color_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring)] " +
  "outline-solid outline-transparent outline-focus outline-offset-focus peer-focus-visible:outline-accent " +
  "group-hover/check:border-text-2 group-hover/check:bg-control group-active/check:scale-[.88] " +
  "motion-reduce:group-active/check:scale-[1] in-[.reduced-motion]:group-active/check:scale-[1] " +
  "peer-checked:border-accent peer-checked:bg-accent " +
  "group-hover/check:peer-checked:border-accent group-hover/check:peer-checked:bg-[color-mix(in_srgb,var(--accent)_88%,var(--text))] " +
  "peer-disabled:border-line peer-disabled:bg-transparent " +
  "peer-disabled:peer-checked:border-transparent peer-disabled:peer-checked:bg-[color-mix(in_srgb,var(--accent)_30%,transparent)]";

// The mark is drawn in from the left by opening a clip. With reduced motion
// it is simply there.
const mark =
  "[&>svg]:size-[calc(var(--icon)*.64)]! [&>svg]:scale-[.6] [&>svg]:opacity-0 [&>svg]:[clip-path:inset(0_100%_0_0)] " +
  "[&>svg]:[transition:opacity_var(--t-fast)_var(--ease),scale_var(--t-base)_var(--spring),clip-path_var(--t-base)_var(--ease)] " +
  "peer-checked:[&>svg]:scale-100 peer-checked:[&>svg]:opacity-100 peer-checked:[&>svg]:[clip-path:inset(0)] " +
  "peer-disabled:peer-checked:[&>svg]:opacity-70 " +
  "motion-reduce:[&>svg]:[clip-path:none] motion-reduce:[&>svg]:scale-100 " +
  "in-[.reduced-motion]:[&>svg]:[clip-path:none] in-[.reduced-motion]:[&>svg]:scale-100";

// The words: a line runs through them from left to right, then they dim.
// Both undo at once when unticked.
const words =
  "[background:linear-gradient(currentColor,currentColor)_no-repeat_0_57%/0%_1px] " +
  "[transition:background-size_var(--t-fast)_var(--ease),color_var(--t-fast)_var(--ease)] " +
  "peer-checked:text-text-3 peer-checked:[background-size:100%_1px] " +
  "peer-checked:[transition:background-size_var(--t-base)_var(--ease),color_var(--t-fast)_var(--ease)_var(--t-base)] " +
  "motion-reduce:[background:none] motion-reduce:peer-checked:line-through " +
  "in-[.reduced-motion]:[background:none] in-[.reduced-motion]:peer-checked:line-through";

/** The round tick of a list item: ticking it marks the item as done. */
export function Checkbox({ children, className, ...input }: CheckboxProps) {
  return (
    <label className={cx(line, className)}>
      <input type="checkbox" className="peer sr-only" {...input} />
      <span aria-hidden className={cx(tick, mark)}>
        <Check />
      </span>
      <span className={words}>{children}</span>
    </label>
  );
}
