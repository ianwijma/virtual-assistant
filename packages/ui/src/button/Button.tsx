// Later, package S5 builds all the core components in `src/core` and moves this file there.
import { type HTMLMotionProps, motion } from "motion/react";
import type { ReactNode } from "react";
import { useMotionTokens } from "../motion";

export type ButtonKind = "default" | "primary" | "quiet" | "danger";
export type ButtonSize = "small" | "regular" | "large";

export type ButtonProps = Omit<HTMLMotionProps<"button">, "children"> & {
  kind?: ButtonKind;
  size?: ButtonSize;
  /** An icon before the label. */
  icon?: ReactNode;
  children?: ReactNode;
};

// The classes use tokens only. The pressed ground and the focus ring follow button.css.
const base =
  "relative inline-flex cursor-pointer select-none items-center justify-center gap-2 whitespace-nowrap " +
  "border border-solid " +
  "transition-colors duration-fast ease-standard " +
  "outline-solid outline-transparent outline-focus outline-offset-focus " +
  "focus-visible:outline-accent " +
  "disabled:pointer-events-none disabled:border-line disabled:bg-control disabled:text-text-3";

// Each kind sets its own colours in full: no two classes fight over one property.
const plain =
  "border-line bg-control hover:bg-control-hover active:bg-control-hover ";
const kinds: Record<ButtonKind, string> = {
  default: `${plain}text-text`,
  primary:
    "border-transparent bg-accent text-on-accent " +
    "hover:bg-[color-mix(in_srgb,var(--accent)_88%,var(--text))] " +
    "active:bg-[color-mix(in_srgb,var(--accent)_78%,var(--text))]",
  quiet:
    "border-transparent bg-transparent text-text hover:bg-control-hover active:bg-control-hover",
  danger: `${plain}text-danger`,
};

const sizes: Record<ButtonSize, string> = {
  small:
    "h-control-sm min-w-control-sm rounded-[calc(var(--r-sm)-2px)] px-3 type-label [&>svg]:size-icon-sm!",
  regular:
    "h-control min-w-control rounded-sm px-pad type-label [&>svg]:size-icon-sm!",
  large:
    "h-control-lg min-w-control-lg rounded-md px-6 type-heading [&>svg]:size-icon!",
};

export function Button({
  kind = "default",
  size = "regular",
  icon,
  disabled,
  className,
  children,
  ...rest
}: ButtonProps) {
  const t = useMotionTokens();
  return (
    <motion.button
      type="button"
      disabled={disabled}
      // The press: a small shrink on the spring easing.
      whileTap={disabled ? undefined : { scale: 0.97 }}
      transition={{ duration: t.fast, ease: t.spring }}
      className={[
        base,
        kinds[kind],
        sizes[size],
        // `!` because the type classes set the whole `font` shorthand.
        "[font-weight:600]!",
        className,
      ]
        .filter(Boolean)
        .join(" ")}
      {...rest}
    >
      {icon}
      {children}
    </motion.button>
  );
}
