import type { HTMLAttributes, MouseEventHandler, ReactNode } from "react";
import { cx } from "../shared/hooks";
import {
  RowEnd,
  RowLeading,
  RowMain,
  rowTouch,
  splitActionAttributes,
} from "../row/Row";

export type SettingProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title" | "onClick"
> & {
  /** An icon before the title. */
  leading?: ReactNode;
  title: ReactNode;
  /** The second line. */
  description?: ReactNode;
  /** Makes the whole line touchable, to open the setting. */
  onClick?: MouseEventHandler<HTMLButtonElement>;
  /** Puts the accent dot after the title, for a setting not saved yet. */
  changed?: boolean;
  /** Quietens the words. The control at the end is disabled by its own prop. */
  disabled?: boolean;
  /**
   * The end of the line: a toggle, a segmented control, a slider, or a value
   * with a chevron (`RowValue`, `RowChevron`).
   */
  children?: ReactNode;
};

/**
 * The settings line: a title in regular weight and a second line, then the
 * control or the value at the end. With `onClick` the line is touchable; the
 * end parts stay their own controls.
 */
export function Setting({
  leading,
  title,
  description,
  onClick,
  changed,
  disabled,
  className,
  children,
  ...attributes
}: SettingProps) {
  const touchable = Boolean(onClick) && !disabled;
  // A touchable line's action attributes belong on its button.
  const [action, others] = splitActionAttributes(attributes);
  const rest = onClick ? others : attributes;
  return (
    <div
      className={cx(
        "relative flex min-h-row min-w-[0] items-center gap-3 px-pad py-2 [&+&]:border-t [&+&]:border-line",
        "[transition:background_var(--t-fast)_var(--ease)]",
        touchable && rowTouch,
        className,
      )}
      {...rest}
    >
      <RowMain
        touchable={Boolean(onClick)}
        disabled={disabled}
        onClick={onClick}
        action={action}
      >
        {leading ? (
          <RowLeading tone={disabled ? "disabled" : "plain"}>
            {leading}
          </RowLeading>
        ) : null}
        <span className="flex min-w-[0] flex-1 flex-col gap-[2px]">
          <span
            className={cx(
              "type-body flex items-center gap-2",
              disabled ? "text-text-3" : "text-text",
            )}
          >
            {title}
            {changed ? (
              <span
                role="img"
                aria-label="Changed"
                className="size-2 flex-none rounded-full bg-accent"
              />
            ) : null}
          </span>
          {description ? (
            <span
              className={cx(
                "type-label",
                disabled ? "text-text-3" : "text-text-2",
              )}
            >
              {description}
            </span>
          ) : null}
        </span>
      </RowMain>
      {/* A control sits straight in the line, so it can size itself; a touchable line wraps its end. */}
      {onClick && children ? (
        <RowEnd touchable={touchable} disabled={disabled}>
          {children}
        </RowEnd>
      ) : (
        children
      )}
    </div>
  );
}
