import { CloudSlash, House } from "@heem/assets/icons";
import type { HTMLAttributes, ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { Label } from "../../../core/label/Label";
import { cx } from "../../../core/shared/hooks";
import { Surface } from "../../../core/surface/Surface";

/** The heading of a group, with its sentence under it. The danger section uses it too. */
export function SettingsGroupHeading({
  heading,
  sentence,
}: {
  heading: ReactNode;
  sentence?: ReactNode;
}) {
  return (
    <div className="flex flex-col pb-1">
      <Label>{heading}</Label>
      {sentence ? (
        <p className="m-[0] px-pad pb-2 type-label text-text-2">{sentence}</p>
      ) : null}
    </div>
  );
}

export type SettingsGroupProps = Omit<HTMLAttributes<HTMLElement>, "title"> & {
  /** The heading, over the box. A heading carries no change dot. */
  heading: ReactNode;
  /** One sentence under the heading, above the box. */
  sentence?: ReactNode;
  /**
   * The lines: `Setting`, a `SettingsLine`, a `SettingsGrid`. The box puts a
   * hairline between them. A group has no primary button: Save is in the save bar.
   */
  children?: ReactNode;
  /** Set when the group sits inside glass: the box takes the control ground and its controls the glass grounds. */
  onGlass?: boolean;
};

// No clipping: a select's list opens past the box. The first and last line round with it.
const boxClass =
  "[&>*+*]:border-t [&>*+*]:border-solid [&>*+*]:border-line [&>:first-child]:rounded-t-[inherit] [&>:last-child]:rounded-b-[inherit]";

/**
 * A section of setting lines: a heading, an optional sentence and a plain
 * surface that holds the lines. Inside glass (`onGlass`) the box has no
 * surface mark and takes the control ground.
 */
export function SettingsGroup({
  heading,
  sentence,
  onGlass,
  className,
  children,
  ...rest
}: SettingsGroupProps) {
  return (
    <section
      className={cx("@container flex w-full min-w-[0] flex-col", className)}
      {...rest}
    >
      <SettingsGroupHeading heading={heading} sentence={sentence} />
      {onGlass ? (
        // No data-surface here, so the controls take their glass grounds from the outer glass.
        <div
          className={cx(
            boxClass,
            "rounded-lg border border-solid border-line [background:var(--control)]",
            // The core select and field have no glass ground of their own: the fields take the solid glass one.
            "[&_button[aria-haspopup=listbox]]:bg-glass-solid!",
            "[&_div:has(>input:not([readonly]):not([type=range]))]:bg-glass-solid!",
            "[&_[role=radiogroup]]:bg-control-hover!",
          )}
        >
          {children}
        </div>
      ) : (
        <Surface className={boxClass}>{children}</Surface>
      )}
    </section>
  );
}

/** The mark "Waiting to send": a small crossed cloud and the words. */
export function WaitingToSend({ className }: { className?: string }) {
  return (
    <span
      className={cx(
        "flex items-center gap-1 type-label text-text-2",
        className,
      )}
    >
      <Icon
        icon={CloudSlash}
        small
        style={{ width: "var(--s-3)", height: "var(--s-3)" }}
      />
      Waiting to send
    </span>
  );
}

/** The tag after a label for a setting that follows the household. */
export function HouseholdTag() {
  return (
    <Chip className="flex-none in-[[data-glass]]:bg-control-hover">
      <Icon icon={House} small />
      Follows the household
    </Chip>
  );
}

/** The tag after a label for a setting that is not available yet. */
export function LaterTag() {
  return (
    <Chip className="flex-none in-[[data-glass]]:bg-control-hover">Later</Chip>
  );
}

export type SettingsLineProps = HTMLAttributes<HTMLDivElement> & {
  /** Home cannot be reached: "Waiting to send" under the control. */
  waiting?: boolean;
};

/**
 * A line that holds one field: a text field, a select, a read-only value, or
 * a `SettingsField` around a segmented control or a slider.
 */
export function SettingsLine({
  waiting,
  className,
  children,
  ...rest
}: SettingsLineProps) {
  return (
    <div
      className={cx("flex min-w-[0] flex-col gap-2 px-pad py-3", className)}
      {...rest}
    >
      {children}
      {waiting ? <WaitingToSend /> : null}
    </div>
  );
}

/**
 * The fields side by side. Two columns only while the group is wider than
 * 520 or more; narrower it is one column. Toggles, rows and sliders never go in it.
 */
export function SettingsGrid({
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      className={cx(
        "grid min-w-[0] grid-cols-1 gap-x-4 gap-y-3 px-pad py-3 @min-[520px]:grid-cols-2",
        className,
      )}
      {...rest}
    />
  );
}

export type SettingsFieldProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** The label over a control that has none of its own, such as a segmented control or a slider. */
  label: ReactNode;
  /** The accent dot after the label. */
  changed?: boolean;
  /** A tag after the label: `<HouseholdTag />` or `<LaterTag />`. */
  tag?: ReactNode;
};

/** A label over a control that brings no label: a segmented control or a slider. */
export function SettingsField({
  label,
  changed,
  tag,
  className,
  children,
  ...rest
}: SettingsFieldProps) {
  return (
    <div
      className={cx("flex w-full min-w-[0] flex-col gap-1", className)}
      {...rest}
    >
      <span className="flex flex-wrap items-center gap-2 type-label text-text-2">
        {label}
        {changed ? <Dot kind="accent" label="Changed" /> : null}
        {tag}
      </span>
      {children}
    </div>
  );
}
