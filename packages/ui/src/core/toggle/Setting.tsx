import type { HTMLAttributes, ReactNode } from "react";
import { cx } from "../shared/hooks";

export type SettingProps = Omit<HTMLAttributes<HTMLDivElement>, "title"> & {
  title: ReactNode;
  /** The second line. */
  description?: ReactNode;
  /** Puts the accent dot beside the title, for a setting not saved yet. */
  changed?: boolean;
  /** Quietens the words. The control at the end is disabled by its own prop. */
  disabled?: boolean;
  /** The control at the end of the line. */
  children?: ReactNode;
};

/**
 * A setting line: a title and a second line, then the control at the end.
 * Used with a toggle, a segmented control or a slider.
 */
export function Setting({
  title,
  description,
  changed,
  disabled,
  className,
  children,
  ...rest
}: SettingProps) {
  return (
    <div
      className={cx(
        "flex min-h-row min-w-[0] items-center gap-3 px-pad py-2 [&+&]:border-t [&+&]:border-line",
        className,
      )}
      {...rest}
    >
      <div className="flex min-w-[0] flex-1 flex-col gap-[2px]">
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
      </div>
      {children}
    </div>
  );
}
