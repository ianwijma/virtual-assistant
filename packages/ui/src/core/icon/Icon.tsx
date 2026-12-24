import type {
  IconProps as PhosphorIconProps,
  Icon as PhosphorIcon,
} from "@heem/assets/icons";
import type { HTMLAttributes, ReactNode } from "react";
import { cx as join } from "../shared/hooks";

export type IconTone = "accent" | "success" | "warning" | "danger";

export type IconProps = Omit<
  PhosphorIconProps,
  "weight" | "size" | "color" | "mirrored"
> & {
  /** A Phosphor icon from `@heem/assets/icons`, such as `Bell`. */
  icon: PhosphorIcon;
  /** The small size: beside a word, inside a control. */
  small?: boolean;
  /** A colour of its own. Without it the icon takes its text's colour. */
  tone?: IconTone;
  /** A name for a screen reader. Without it the icon is hidden from one. */
  label?: string;
};

const tones: Record<IconTone, string> = {
  accent: "text-accent-text",
  success: "text-success",
  warning: "text-warning",
  danger: "text-danger",
};

/** One icon, in the size of the tokens and the colour of its text. */
export function Icon({
  icon: Glyph,
  small,
  tone,
  label,
  className,
  style,
  ...rest
}: IconProps) {
  const size = small ? "var(--icon-sm)" : "var(--icon)";
  return (
    <Glyph
      weight="regular"
      // The size is set here as well, so one icon can differ from the provider's.
      style={{ width: size, height: size, ...style }}
      className={join("block flex-none", tone && tones[tone], className)}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      role={label ? "img" : undefined}
      {...rest}
    />
  );
}

export type IconBoxProps = Omit<HTMLAttributes<HTMLSpanElement>, "children"> & {
  /** The icon, such as `<Icon icon={Bell} small />`. */
  children: ReactNode;
  /** The large box, for a device or an area. */
  large?: boolean;
  /** The soft accent ground, with the icon in the accent. */
  accent?: boolean;
  /** A ring in the accent: the tile that is on. */
  selected?: boolean;
};

/** A rounded square that gives an icon a place. */
export function IconBox({
  large,
  accent,
  selected,
  className,
  children,
  ...rest
}: IconBoxProps) {
  return (
    <span
      className={join(
        "relative grid flex-none place-items-center",
        large
          ? "size-control rounded-md [&>svg]:size-icon!"
          : "size-control-sm rounded-sm [&>svg]:size-icon-sm!",
        accent
          ? // On glass the soft ground is laid on solid, as a chip is.
            "bg-accent-soft text-accent-text in-[[data-glass]]:[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--glass-solid)]"
          : "bg-control text-text-2",
        selected && "outline-solid outline-focus outline-accent",
        className,
      )}
      {...rest}
    >
      {children}
    </span>
  );
}

export type IconSymbolProps = Omit<
  HTMLAttributes<HTMLSpanElement>,
  "children"
> & {
  children: ReactNode;
};

/** The round symbol for a set-up step or an empty screen. */
export function IconSymbol({ className, children, ...rest }: IconSymbolProps) {
  return (
    <span
      className={join(
        "grid size-[calc(var(--s-12)+var(--s-2))] flex-none place-items-center rounded-full",
        "bg-accent-soft text-accent-text",
        "in-[[data-glass]]:[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--glass-solid)]",
        className,
      )}
      {...rest}
    >
      {children}
    </span>
  );
}
