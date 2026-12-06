import type { HTMLAttributes } from "react";
import { cx } from "../../../core/shared/hooks";

export type StepDotsProps = Omit<HTMLAttributes<HTMLDivElement>, "children"> & {
  /** How many steps there are, the welcome among them. */
  count: number;
  /** The step now, counted from 0. */
  current: number;
};

/**
 * The dots of the steps: done is filled, the one now is longer, the rest an
 * open ring. Decision 1040 makes this a shared component of `packages/ui`;
 * until then it lives here.
 * Core's `Steps` draws the same dots.
 */
export function StepDots({
  count,
  current,
  className,
  ...rest
}: StepDotsProps) {
  return (
    <div
      role="img"
      aria-label={`Step ${current + 1} of ${count}`}
      className={cx("flex items-center justify-center gap-2", className)}
      {...rest}
    >
      {Array.from({ length: count }, (_, step) => (
        <i
          // The steps never reorder, so the place is the key.
          key={step}
          className={cx(
            "box-border block h-2 rounded-full border-[1.5px] border-solid transition-colors duration-base ease-standard",
            step === current ? "w-6" : "w-2",
            step <= current
              ? "border-accent bg-accent"
              : "border-text-3 bg-transparent",
          )}
        />
      ))}
    </div>
  );
}
