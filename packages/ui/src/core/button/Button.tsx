import type { ComponentPropsWithRef, ReactNode } from "react";
import { cx } from "../shared/hooks";

export type ButtonKind = "default" | "primary" | "quiet" | "warning" | "danger";
export type ButtonSize = "small" | "regular" | "large";

export type ButtonProps = ComponentPropsWithRef<"button"> & {
  kind?: ButtonKind;
  size?: ButtonSize;
  /** An icon before the word. */
  icon?: ReactNode;
  /** A small icon after the word, such as the arrow of a menu. */
  trailingIcon?: ReactNode;
  /** An icon alone makes a square button. Give it an `aria-label`. */
  iconOnly?: boolean;
  /** As wide as its place. */
  block?: boolean;
  /** Waiting: the button keeps its width and shows a loader in place of its word. */
  waiting?: boolean;
  children?: ReactNode;
};

// The classes use tokens only. The pressed ground and the focus ring follow button.css.
const base =
  "relative cursor-pointer select-none items-center justify-center gap-2 whitespace-nowrap " +
  "border border-solid " +
  // The press shrinks the button on the spring; the colours fade on the
  // standard easing. CSS, so the pressed still can be shown in a story.
  "transition-[scale,color,background-color,border-color,outline-color] duration-fast " +
  "ease-[var(--spring),var(--ease),var(--ease),var(--ease),var(--ease)] " +
  "active:scale-[0.97] disabled:scale-[1] motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1] " +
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
  // Filled, for going on with something that has a catch. The word takes the
  // colour made for a filled ground: white in light, near black in dark.
  warning:
    "border-transparent bg-warning text-on-accent " +
    "hover:bg-[color-mix(in_srgb,var(--warning)_88%,var(--text))] " +
    "active:bg-[color-mix(in_srgb,var(--warning)_78%,var(--text))]",
  // A coloured word never sits straight on glass, so on glass the ground is solid.
  danger:
    `${plain}text-danger ` +
    "in-[[data-glass]]:bg-glass-solid " +
    "in-[[data-glass]]:hover:bg-[color-mix(in_srgb,var(--danger)_8%,var(--glass-solid))] " +
    "in-[[data-glass]]:active:bg-glass-solid",
};

const sizes: Record<ButtonSize, string> = {
  small:
    "h-control-sm min-w-control-sm rounded-[calc(var(--r-sm)-2px)] type-label [&>svg]:size-icon-sm!",
  regular:
    "h-control min-w-control rounded-sm type-label [&>svg]:size-icon-sm!",
  large:
    "h-control-lg min-w-control-lg rounded-md type-heading [&>svg]:size-icon!",
};
const sides: Record<ButtonSize, string> = {
  small: "px-3",
  regular: "px-pad",
  large: "px-6",
};
// An icon alone is a square, and its icon is the larger one (the small button keeps the small one).
const squares: Record<ButtonSize, string> = {
  small: "w-control-sm [&>svg]:size-icon-sm!",
  regular: "w-control [&>svg]:size-icon!",
  large: "w-control-lg [&>svg]:size-icon!",
};

// The loader turns even with reduced motion: it is a sign of waiting.
// The page's ring is a pseudo-element, which is not border-box: the ring is
// the icon size plus its two borders.
const loader =
  "pointer-events-none absolute size-[calc(var(--icon-sm)+4px)] animate-spin rounded-full border-2 border-solid " +
  "[animation-duration:800ms] transition-opacity duration-fast ease-standard";
const loaderColours: Record<ButtonKind, string> = {
  default:
    "border-[color-mix(in_srgb,var(--text)_25%,transparent)] border-t-text",
  quiet:
    "border-[color-mix(in_srgb,var(--text)_25%,transparent)] border-t-text",
  danger:
    "border-[color-mix(in_srgb,var(--text)_25%,transparent)] border-t-text",
  primary:
    "border-[color-mix(in_srgb,var(--on-accent)_35%,transparent)] border-t-on-accent",
  warning:
    "border-[color-mix(in_srgb,var(--on-accent)_35%,transparent)] border-t-on-accent",
};

export function Button({
  kind = "default",
  size = "regular",
  icon,
  trailingIcon,
  iconOnly,
  block,
  waiting,
  disabled,
  className,
  children,
  onClick,
  onKeyDown,
  onKeyUp,
  onPointerDown,
  onMouseDown,
  ...rest
}: ButtonProps) {
  return (
    <button
      type="button"
      disabled={disabled}
      // For the question over a sheet: its Save presses this one.
      data-primary={kind === "primary" ? "" : undefined}
      aria-busy={waiting || undefined}
      aria-disabled={waiting || undefined}
      // While waiting, the caller's activation handlers are not called either
      // (a menu trigger would open on ArrowDown). Tab is not handled here.
      onKeyDown={waiting ? undefined : onKeyDown}
      onKeyUp={waiting ? undefined : onKeyUp}
      onPointerDown={waiting ? undefined : onPointerDown}
      onMouseDown={waiting ? undefined : onMouseDown}
      // A waiting button stays focusable but does nothing: no click, no form submit.
      onClick={(event) => {
        if (waiting) {
          event.preventDefault();
          event.stopPropagation();
          return;
        }
        onClick?.(event);
      }}
      className={cx(
        base,
        block ? "flex w-full" : "inline-flex",
        kinds[kind],
        sizes[size],
        iconOnly ? `${squares[size]} px-[0px]` : sides[size],
        waiting && "pointer-events-none text-transparent!",
        // `!` because the type classes set the whole `font` shorthand.
        "[font-weight:600]!",
        className,
      )}
      {...rest}
    >
      {icon}
      {children}
      {trailingIcon ? (
        <span className="flex [&>svg]:size-[12px]!">{trailingIcon}</span>
      ) : null}
      <span
        aria-hidden="true"
        className={cx(
          loader,
          loaderColours[kind],
          waiting ? "opacity-100" : "opacity-0",
        )}
      />
    </button>
  );
}
