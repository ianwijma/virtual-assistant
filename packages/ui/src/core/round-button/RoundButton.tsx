import { motion } from "motion/react";
import {
  type ComponentPropsWithRef,
  type HTMLAttributes,
  type ReactNode,
  useEffect,
  useRef,
} from "react";
import { useMotionTokens } from "../../motion";
import { cx as join, useIsReducedMotion } from "../shared/hooks";

export type RoundButtonKind = "glass" | "primary" | "end" | "wide";
export type RoundButtonSize = "small" | "regular" | "large";

export type RoundButtonProps = ComponentPropsWithRef<"button"> & {
  /** Glass is the usual one. Primary is a small accent one, such as send. End is the danger fill. Wide is the Talk pill. */
  kind?: RoundButtonKind;
  size?: RoundButtonSize;
  /** The icon in the circle. */
  icon: ReactNode;
  /** The word under the circle. */
  caption?: string;
  /** Switched on: the accent fill, such as the chat shown or the captions. */
  on?: boolean;
  /** The slashed microphone in the danger colour, on a solid ground. */
  muted?: boolean;
  /** The word of the wide form, such as Talk. */
  children?: ReactNode;
};

const base =
  "relative grid flex-none cursor-pointer select-none place-items-center rounded-full border border-solid p-[0px] " +
  // The press shrinks the button on the spring; the colours fade on the
  // standard easing. CSS, so the pressed still can be shown in a story.
  "transition-[scale,background-color,color,box-shadow] duration-fast " +
  "ease-[var(--spring),var(--ease),var(--ease),var(--ease)] " +
  "active:scale-[0.94] disabled:scale-[1] motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1] " +
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent " +
  "disabled:pointer-events-none disabled:opacity-50";

// On the stage a filled button keeps the shadow of the glass one; on glass
// or a plain surface it has none.
const stageShadow =
  "shadow-[var(--shadow-1),inset_0_1px_0_var(--glass-edge)] " +
  "in-[[data-glass]]:shadow-none in-[[data-surface]]:shadow-none";

// On glass or a plain surface, a round button is a control and not glass of its own.
const glass =
  "border-glass-edge bg-glass text-text backdrop-blur-glass backdrop-saturate-[var(--glass-saturate)] " +
  "shadow-[var(--shadow-1),inset_0_1px_0_var(--glass-edge)] hover:bg-glass-thick active:bg-glass-thick " +
  "in-[[data-glass]]:border-line in-[[data-glass]]:bg-control in-[[data-glass]]:shadow-none in-[[data-glass]]:backdrop-filter-none " +
  "in-[[data-glass]]:hover:bg-control-hover in-[[data-glass]]:active:bg-control-hover " +
  "in-[[data-surface]]:border-line in-[[data-surface]]:bg-control in-[[data-surface]]:shadow-none in-[[data-surface]]:backdrop-filter-none " +
  "in-[[data-surface]]:hover:bg-control-hover in-[[data-surface]]:active:bg-control-hover";

const accent =
  `${stageShadow} border-transparent bg-accent text-on-accent ` +
  "hover:bg-[color-mix(in_srgb,var(--accent)_88%,var(--text))] " +
  "active:bg-[color-mix(in_srgb,var(--accent)_78%,var(--text))]";

const kinds: Record<RoundButtonKind, string> = {
  glass,
  primary: accent,
  wide: accent,
  end:
    `${stageShadow} border-transparent bg-danger text-on-accent ` +
    "hover:bg-[color-mix(in_srgb,var(--danger)_88%,var(--text))] " +
    "active:bg-[color-mix(in_srgb,var(--danger)_78%,var(--text))]",
};

const muted =
  "border-line bg-glass-solid text-danger shadow-[var(--shadow-1)] " +
  "hover:bg-[color-mix(in_srgb,var(--glass-solid)_92%,var(--text))] " +
  "active:bg-[color-mix(in_srgb,var(--glass-solid)_85%,var(--text))]";

const sizes: Record<RoundButtonSize, string> = {
  small: "size-control [&_svg]:size-icon!",
  regular: "size-control-lg [&_svg]:size-icon!",
  large:
    "size-[calc(var(--control-h-lg)+var(--s-6))] [&_svg]:size-[calc(var(--icon)*1.5)]!",
};

const wide =
  "inline-flex h-control min-w-control gap-2 px-6 type-body-strong whitespace-nowrap [&_svg]:size-icon-sm!";

export function RoundButton({
  kind = "glass",
  size = "regular",
  icon,
  caption,
  on,
  muted: isMuted,
  disabled,
  className,
  children,
  ...rest
}: RoundButtonProps) {
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  const seen = useRef(false);
  useEffect(() => {
    seen.current = true;
  }, []);
  // The icon of a button that has just become muted swaps in with a small spring.
  const swap = isMuted && seen.current;
  const colours =
    kind === "glass" && on
      ? kinds.primary
      : kind === "glass" && isMuted
        ? muted
        : kinds[kind];
  const button = (
    <button
      type="button"
      disabled={disabled}
      aria-pressed={on}
      // The word under the circle is the button's name.
      aria-label={caption}
      className={join(
        base,
        colours,
        kind === "wide" ? wide : sizes[size],
        className,
      )}
      {...rest}
    >
      <motion.span
        key={isMuted ? "muted" : "live"}
        className="grid place-items-center"
        initial={swap ? { opacity: 0, scale: still ? 1 : 0.6 } : false}
        animate={{ opacity: 1, scale: 1 }}
        transition={{ duration: t.base, ease: t.spring }}
      >
        {icon}
      </motion.span>
      {children}
    </button>
  );
  if (!caption) return button;
  return (
    <RoundButtonItem dimmed={disabled}>
      {button}
      <span
        aria-hidden="true"
        className="whitespace-nowrap rounded-full bg-glass px-2 py-[1px] text-center text-text backdrop-blur-glass type-caption normal-case"
      >
        {caption}
      </span>
    </RoundButtonItem>
  );
}

/** A circle with its word under it. */
export function RoundButtonItem({
  dimmed,
  className,
  ...rest
}: HTMLAttributes<HTMLSpanElement> & { dimmed?: boolean }) {
  return (
    <span
      className={join(
        "flex flex-col items-center gap-1",
        dimmed && "[&>span]:opacity-50",
        className,
      )}
      {...rest}
    />
  );
}

/** A row of round buttons, spaced as the call draws them. */
export function RoundButtonRow({
  large,
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement> & { large?: boolean }) {
  return (
    <div
      className={join(
        "flex items-start justify-center",
        large ? "gap-8" : "gap-6",
        className,
      )}
      {...rest}
    />
  );
}
