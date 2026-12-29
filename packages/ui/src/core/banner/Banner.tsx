import type { HTMLAttributes, ReactNode } from "react";
import { cx } from "../shared/hooks";

export type BannerKind = "neutral" | "news" | "warning" | "error";

export type BannerProps = Omit<HTMLAttributes<HTMLDivElement>, "children"> & {
  /** Neutral is a plain notice; news is something new to have; warning is "out of reach"; error is a change not saved. */
  kind?: BannerKind;
  /** The words. Keep them short: they wrap where the banner is narrow. */
  children: ReactNode;
  /** At most one small button at the end, such as `<Button size="small">`. */
  action?: ReactNode;
};

// The dot and the line carry the kind, so the words keep the usual colour.
const kinds: Record<BannerKind, { dot: string; line: string }> = {
  neutral: { dot: "bg-text-3", line: "border-b-text-3" },
  news: { dot: "bg-accent", line: "border-b-accent" },
  warning: { dot: "bg-warning", line: "border-b-warning" },
  error: { dot: "bg-danger", line: "border-b-danger" },
};

/** A message across the top of a screen or of a part. Plain, never glass. */
export function Banner({
  kind = "neutral",
  action,
  className,
  children,
  ...rest
}: BannerProps) {
  return (
    <div
      role={kind === "error" ? "alert" : "status"}
      className={cx(
        "flex min-h-[calc(var(--control-h-sm)+var(--s-2))] w-full items-center gap-2 bg-surface-2 px-pad py-1",
        "type-label border-x-0 border-t-0 border-b-2 border-solid text-text",
        kinds[kind].line,
        className,
      )}
      {...rest}
    >
      <span
        aria-hidden="true"
        className={cx("size-2 flex-none rounded-full", kinds[kind].dot)}
      />
      <span className="min-w-[0] flex-1">{children}</span>
      {action ? <span className="flex flex-none">{action}</span> : null}
    </div>
  );
}

export type BannerSlotProps = {
  /** Shows the banner: it grows down and pushes the content below it down. */
  open: boolean;
  children: ReactNode;
  className?: string;
};

// A banner is not pressed, so it has no overshoot: height and fade, base in,
// fast out. With reduced motion only the fade stays.
const slot =
  "grid grid-rows-[0fr] opacity-0 " +
  "[transition:grid-template-rows_var(--t-fast)_var(--ease),opacity_var(--t-fast)_var(--ease)] " +
  "motion-reduce:[transition-property:opacity] in-[.reduced-motion]:[transition-property:opacity]";
const slotOpen =
  "grid grid-rows-[1fr] opacity-100 " +
  "[transition:grid-template-rows_var(--t-base)_var(--ease),opacity_var(--t-base)_var(--ease)] " +
  "motion-reduce:[transition-property:opacity] in-[.reduced-motion]:[transition-property:opacity]";

/** Wraps a banner so it grows in and out instead of jumping. */
export function BannerSlot({ open, children, className }: BannerSlotProps) {
  return (
    <div
      aria-hidden={open ? undefined : true}
      inert={!open}
      className={cx(open ? slotOpen : slot, className)}
    >
      <div className="min-h-[0] overflow-hidden">{children}</div>
    </div>
  );
}
