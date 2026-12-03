import { CaretRight } from "@heem/assets/icons";
import { motion } from "motion/react";
import type { HTMLAttributes, KeyboardEvent, ReactNode } from "react";
import { useMotionTokens } from "../../motion";
import { cx, useIsReducedMotion } from "../shared/hooks";
import { Glass } from "../surface/Surface";

export type ListKind = "plain" | "inset" | "float";

export type ListProps = HTMLAttributes<HTMLDivElement> & {
  /**
   * Plain: hairlines between the rows, inside a surface. Inset: no lines, the
   * chosen row has its own round ground. Float: a gap between glass rows.
   */
  kind?: ListKind;
};

const listKinds: Record<ListKind, string> = {
  // Inside a plain surface the list keeps the corners of the surface.
  plain:
    "overflow-hidden rounded-[inherit] [&>*+*]:border-t [&>*+*]:border-line [&>*+*]:border-solid",
  inset: "gap-[2px] p-1 [&>*]:rounded-md",
  float: "gap-2",
};

/** The column of rows. */
export function List({ kind = "plain", className, ...rest }: ListProps) {
  return (
    <div
      className={cx("flex flex-col", listKinds[kind], className)}
      {...rest}
    />
  );
}

export type RowProps = Omit<HTMLAttributes<HTMLDivElement>, "title"> & {
  /** At the start: an icon, or an avatar. */
  leading?: ReactNode;
  title: ReactNode;
  /** The second line. */
  description?: ReactNode;
  /** At the end: a time, a value, a chevron, a number or a small button. */
  end?: ReactNode;
  /** The chosen row, in the soft accent. */
  selected?: boolean;
  /** Snoozed: faded. */
  dimmed?: boolean;
  disabled?: boolean;
  /** The accent dot before the line, until it is saved. */
  changed?: boolean;
  /** The words in the danger colour. */
  danger?: boolean;
  /** A new notification: the soft accent over glass. */
  fresh?: boolean;
  /** The second line beside the title, for the compact launcher. */
  inline?: boolean;
  /** A closed glass card, one per card. Stack them in a `float` list. */
  float?: boolean;
  /** A floating row that grows in where it belongs. */
  entering?: boolean;
};

const base =
  "relative flex min-h-row min-w-[0] items-center gap-3 text-left text-text type-body " +
  "[transition:background_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring),opacity_var(--t-base)_var(--ease)] " +
  // The ring sits inside the row, so a list does not cut it off.
  "outline-solid outline-transparent outline-focus outline-offset-[calc(var(--focus-ring)*-1)] focus-visible:outline-accent";

// A row you can touch: pointing darkens the ground, pressing darkens it more.
const pressed = "active:bg-[color-mix(in_srgb,var(--text)_16%,transparent)]";
const touch = `cursor-pointer hover:bg-control-hover ${pressed}`;
// A floating glass row also gives under a press.
const touchFloat = `cursor-pointer hover:bg-glass-thick ${pressed} active:scale-[.98] motion-reduce:active:scale-100 in-[.reduced-motion]:active:scale-100`;

const soft =
  "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--glass)]!";

/**
 * The list row, the part used most. It is plain inside a list, and floats as
 * glass when it is a card. Give it `onClick` to make it touchable.
 */
export function Row({
  leading,
  title,
  description,
  end,
  selected,
  dimmed,
  disabled,
  changed,
  danger,
  fresh,
  inline,
  float,
  entering,
  className,
  onClick,
  onKeyDown,
  onKeyUp,
  ...rest
}: RowProps) {
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  const touchable = Boolean(onClick) && !disabled;

  const press = (event: KeyboardEvent<HTMLDivElement>) => {
    onKeyDown?.(event);
    if (!touchable || event.target !== event.currentTarget) return;
    // Like a button: Enter at key-down, Space at key-up (and no page scroll).
    if (event.key === "Enter") {
      event.preventDefault();
      event.currentTarget.click();
    } else if (event.key === " ") {
      event.preventDefault();
    }
  };

  const release = (event: KeyboardEvent<HTMLDivElement>) => {
    onKeyUp?.(event);
    if (!touchable || event.target !== event.currentTarget) return;
    if (event.key === " ") {
      event.preventDefault();
      event.currentTarget.click();
    }
  };

  const classes = cx(
    base,
    float ? "px-3 py-2" : "px-pad py-2",
    float ? "rounded-lg" : "",
    touchable && !selected && (float ? touchFloat : touch),
    touchable && selected && float ? touchFloat : "",
    selected && !float && "bg-accent-soft",
    selected && float && soft,
    fresh && float && soft,
    dimmed && "opacity-[.55]",
    disabled && "pointer-events-none text-text-3",
    // A coloured word never sits straight on glass, so on glass the ground is solid.
    danger && (float ? "bg-glass-solid!" : "in-[[data-glass]]:bg-glass-solid"),
    className,
  );

  const content = (
    <>
      {changed ? (
        <span
          role="img"
          aria-label="Changed"
          className="absolute top-1/2 left-[calc(var(--pad)/2-var(--s-1)+1px)] mt-[calc(var(--s-1)*-1)] size-2 rounded-full bg-accent"
        />
      ) : null}
      {leading ? (
        <span
          className={cx(
            "flex flex-none items-center",
            disabled
              ? "text-text-3"
              : danger
                ? "text-danger"
                : selected
                  ? "text-text"
                  : "text-text-2",
          )}
        >
          {leading}
        </span>
      ) : null}
      <span
        className={cx(
          "flex min-w-[0] flex-1",
          inline ? "items-baseline gap-2" : "flex-col",
        )}
      >
        <span
          className={cx(
            "overflow-hidden text-ellipsis whitespace-nowrap",
            description && !inline ? "type-body-strong" : "type-body",
            inline && "max-w-[60%] flex-none",
            danger && !disabled && "text-danger",
          )}
        >
          {title}
        </span>
        {description ? (
          <span
            className={cx(
              "type-label overflow-hidden text-ellipsis whitespace-nowrap",
              inline && "min-w-[0] flex-1",
              disabled ? "text-text-3" : "text-text-2",
            )}
          >
            {description}
          </span>
        ) : null}
      </span>
      {end ? (
        <span
          className={cx(
            "flex flex-none items-center gap-2",
            disabled ? "text-text-3" : "text-text-2",
          )}
        >
          {end}
        </span>
      ) : null}
    </>
  );

  const shared = {
    role: touchable ? "button" : undefined,
    tabIndex: touchable ? 0 : undefined,
    "aria-disabled": disabled || undefined,
    "aria-current": selected || undefined,
    onClick: disabled ? undefined : onClick,
    onKeyDown: press,
    onKeyUp: release,
    ...rest,
  };

  if (!float) {
    return (
      <div {...shared} className={classes}>
        {content}
      </div>
    );
  }
  return (
    <motion.div
      initial={entering ? { opacity: 0, scale: still ? 1 : 0.9 } : false}
      animate={{ opacity: 1, scale: 1 }}
      transition={{ duration: t.base, ease: t.spring }}
      style={{ transformOrigin: "50% 0" }}
    >
      <Glass {...shared} className={classes}>
        {content}
      </Glass>
    </motion.div>
  );
}

/** A value at the end of a row. */
export function RowValue({
  className,
  ...rest
}: HTMLAttributes<HTMLSpanElement>) {
  return (
    <span
      className={cx("type-label whitespace-nowrap text-text-2", className)}
      {...rest}
    />
  );
}

/** A time at the end of a row. */
export function RowTime({
  className,
  ...rest
}: HTMLAttributes<HTMLSpanElement>) {
  return (
    <span
      className={cx("type-caption whitespace-nowrap text-text-2", className)}
      {...rest}
    />
  );
}

/** A number at the end of a row, such as a timer's time. */
export function RowNumber({
  className,
  ...rest
}: HTMLAttributes<HTMLSpanElement>) {
  return (
    <span
      className={cx(
        "type-body-strong whitespace-nowrap text-text tabular-nums",
        className,
      )}
      {...rest}
    />
  );
}

/** The chevron of a row that opens something. */
export function RowChevron({ className }: { className?: string }) {
  return (
    <span
      aria-hidden="true"
      className={cx("flex text-text-3 [&>svg]:size-icon-sm!", className)}
    >
      <CaretRight />
    </span>
  );
}
