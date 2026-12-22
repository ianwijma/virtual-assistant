import { CaretRight } from "@heem/assets/icons";
import { motion } from "motion/react";
import type { HTMLAttributes, MouseEventHandler, ReactNode } from "react";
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

export type RowProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title" | "onClick"
> & {
  /** At the start: an icon, or an avatar. */
  leading?: ReactNode;
  title: ReactNode;
  /** The second line. */
  description?: ReactNode;
  /** At the end: a time, a value, a chevron, a number or a small button. */
  end?: ReactNode;
  /** Makes the row touchable. It is a real button beside its `end` parts. */
  onClick?: MouseEventHandler<HTMLButtonElement>;
  /** The chosen row, in the soft accent. */
  selected?: boolean;
  /** Snoozed: faded. */
  dimmed?: boolean;
  disabled?: boolean;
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
  /** Lets the second line wrap instead of being cut with an ellipsis. */
  wrapDescription?: boolean;
  /** Lets the title wrap instead of being cut with an ellipsis. */
  wrapTitle?: boolean;
};

const actionKeys = [
  "aria-expanded",
  "aria-controls",
  "aria-label",
  "aria-haspopup",
  "aria-pressed",
  "aria-current",
  "aria-labelledby",
  "aria-describedby",
  "aria-disabled",
  "aria-keyshortcuts",
] as const;

/** The ARIA attributes that describe what a touchable row does. */
export type RowActionAttributes = Pick<
  HTMLAttributes<HTMLElement>,
  (typeof actionKeys)[number]
>;

/** Splits the action attributes (for the button) from the rest (for the root). */
export function splitActionAttributes<T extends RowActionAttributes>(
  attributes: T,
): [RowActionAttributes, Omit<T, (typeof actionKeys)[number]>] {
  const action: Record<string, unknown> = {};
  const rest: Record<string, unknown> = { ...attributes };
  for (const key of actionKeys) {
    if (key in rest) {
      action[key] = rest[key];
      delete rest[key];
    }
  }
  return [action, rest as Omit<T, (typeof actionKeys)[number]>];
}

// The ring is drawn by the stretched button (see `RowMain`), so a list does not cut it off.
export const rowBase =
  "relative flex min-h-row min-w-[0] items-center gap-3 text-left text-text type-body " +
  "[transition:background_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring),opacity_var(--t-base)_var(--ease)]";

// A row you can touch: pointing darkens the ground, pressing darkens it more.
const pressed = "active:bg-[color-mix(in_srgb,var(--text)_16%,transparent)]";
export const rowTouch = `cursor-pointer hover:bg-control-hover ${pressed}`;
// A floating glass row also gives under a press.
const touchFloat = `cursor-pointer hover:bg-glass-thick ${pressed} active:scale-[.98] motion-reduce:active:scale-100 in-[.reduced-motion]:active:scale-100`;

const soft =
  "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--glass)]!";

/**
 * The part of a row that is touched: the leading part and the words. When the
 * row is touchable it is a real button that is stretched over the whole row,
 * and the `end` parts sit above it as its siblings, so nothing is nested.
 */
export function RowMain({
  touchable,
  disabled,
  selected,
  onClick,
  action,
  className,
  children,
}: {
  touchable?: boolean;
  disabled?: boolean;
  selected?: boolean;
  onClick?: MouseEventHandler<HTMLButtonElement>;
  /** The ARIA attributes of the action, set on the button. */
  action?: RowActionAttributes;
  className?: string;
  children?: ReactNode;
}) {
  const shared = cx(
    "flex min-w-[0] flex-1 items-center gap-3 text-left",
    className,
  );
  if (!touchable) return <div className={shared}>{children}</div>;
  return (
    <button
      type="button"
      disabled={disabled}
      aria-current={selected || undefined}
      {...action}
      onClick={onClick}
      className={cx(
        shared,
        "cursor-pointer outline-none disabled:cursor-default",
        // The stretched cover carries the pointer and the focus ring of the whole row.
        "after:absolute after:inset-[0px] after:rounded-[inherit] after:outline-solid after:outline-transparent after:outline-focus after:outline-offset-[calc(var(--focus-ring)*-1)] focus-visible:after:outline-accent",
      )}
    >
      {children}
    </button>
  );
}

/**
 * The end of a row. It lies above the stretched button; its words let the
 * press through to the row, and its controls take their own presses.
 */
export function RowEnd({
  touchable,
  disabled,
  children,
}: {
  touchable?: boolean;
  disabled?: boolean;
  children?: ReactNode;
}) {
  return (
    <span
      className={cx(
        "relative flex flex-none items-center gap-2",
        disabled ? "text-text-3" : "text-text-2",
        touchable &&
          "pointer-events-none [&_:is(a,button,input,select,textarea,label)]:pointer-events-auto",
      )}
    >
      {children}
    </span>
  );
}

/** The icon before a row. */
export function RowLeading({
  tone,
  children,
}: {
  tone: "disabled" | "danger" | "selected" | "plain";
  children?: ReactNode;
}) {
  return (
    <span
      className={cx(
        "flex flex-none items-center",
        tone === "disabled" && "text-text-3",
        tone === "danger" && "text-danger",
        tone === "selected" && "text-text",
        tone === "plain" && "text-text-2",
      )}
    >
      {children}
    </span>
  );
}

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
  danger,
  fresh,
  inline,
  float,
  entering,
  wrapDescription,
  wrapTitle,
  className,
  onClick,
  ...attributes
}: RowProps) {
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  const interactive = Boolean(onClick);
  // A touchable row's action attributes belong on its button, which is what
  // gets the focus. A row that cannot be touched keeps them on the root.
  const [action, others] = splitActionAttributes(attributes);
  const rest = interactive ? others : attributes;
  const touchable = interactive && !disabled;

  const classes = cx(
    rowBase,
    float ? "px-3 py-2" : "px-pad py-2",
    float ? "rounded-lg" : "",
    touchable && !selected && (float ? touchFloat : rowTouch),
    touchable && selected && float ? touchFloat : "",
    selected && !float && "bg-accent-soft",
    selected && float && soft,
    fresh && float && soft,
    dimmed && "opacity-[.55]",
    // The row itself keeps the pointer events, so the default pointer shows
    // over it rather than the pointer of what lies below; its parts take none.
    disabled && "cursor-default text-text-3 [&>*]:pointer-events-none",
    // A coloured word never sits straight on glass, so on glass the ground is solid.
    danger && (float ? "bg-glass-solid!" : "in-[[data-glass]]:bg-glass-solid"),
    className,
  );

  const content = (
    <>
      <RowMain
        touchable={interactive}
        disabled={disabled}
        selected={selected}
        onClick={onClick}
        action={action}
      >
        {leading ? (
          <RowLeading
            tone={
              disabled
                ? "disabled"
                : danger
                  ? "danger"
                  : selected
                    ? "selected"
                    : "plain"
            }
          >
            {leading}
          </RowLeading>
        ) : null}
        <span
          className={cx(
            "flex min-w-[0] flex-1",
            inline ? "items-baseline gap-2" : "flex-col",
          )}
        >
          <span
            className={cx(
              wrapTitle
                ? "break-words"
                : "overflow-hidden text-ellipsis whitespace-nowrap",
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
                "type-label",
                wrapDescription
                  ? "break-words"
                  : "overflow-hidden text-ellipsis whitespace-nowrap",
                inline && "min-w-[0] flex-1",
                disabled ? "text-text-3" : "text-text-2",
              )}
            >
              {description}
            </span>
          ) : null}
        </span>
      </RowMain>
      {end ? (
        <RowEnd touchable={touchable} disabled={disabled}>
          {end}
        </RowEnd>
      ) : null}
    </>
  );

  if (!float) {
    return (
      <div {...rest} className={classes}>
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
      <Glass {...rest} className={classes}>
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
