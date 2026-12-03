import { type HTMLMotionProps, motion, useReducedMotion } from "motion/react";
import { type HTMLAttributes, type ReactNode, useEffect, useRef } from "react";
import { useMotionTokens } from "../../motion";
import { formatCount } from "./count";

export type DotKind = "neutral" | "accent" | "success" | "warning" | "danger";

const dotColours: Record<DotKind, string> = {
  neutral: "text-text-2",
  accent: "text-accent",
  success: "text-success",
  warning: "text-warning",
  danger: "text-danger",
};

function join(...parts: (string | false | undefined)[]) {
  return parts.filter(Boolean).join(" ");
}

// The arrival of a mark: it pops on with the light overshoot, or just fades.
function usePop(pop: boolean | undefined) {
  const t = useMotionTokens();
  const still = useReducedMotion();
  return {
    initial: pop
      ? still
        ? { opacity: 0 }
        : { opacity: 0, scale: 0.2 }
      : false,
    animate: { opacity: 1, scale: 1 },
    transition: { duration: t.base, ease: t.spring },
  } as const;
}

type MarkProps = Omit<
  HTMLMotionProps<"span">,
  "children" | "initial" | "animate" | "transition"
>;

export type DotProps = MarkProps & {
  /** Without a kind the dot takes the colour of its text. */
  kind?: DotKind;
  /** The dot arrives with a pop. */
  pop?: boolean;
  /** Words for a screen reader. Without them the dot is only a picture. */
  label?: string;
};

/** A small mark that says something is new, changed or waiting. */
export function Dot({ kind, pop, label, className, ...rest }: DotProps) {
  const motionProps = usePop(pop);
  return (
    <motion.span
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      className={join(
        "inline-block size-2 flex-none rounded-full bg-current transition-colors duration-fast ease-standard",
        kind && dotColours[kind],
        className,
      )}
      {...motionProps}
      {...rest}
    />
  );
}

export type CountProps = MarkProps & {
  /** The number. 100 or more shows as 99+. */
  value: number;
  neutral?: boolean;
  /** The count arrives with a pop. */
  pop?: boolean;
  /** The count pops a little each time its number changes. */
  bump?: boolean;
};

/** A small round badge with a number, in the accent. */
export function Count({
  value,
  neutral,
  pop,
  bump,
  className,
  ...rest
}: CountProps) {
  const t = useMotionTokens();
  const still = useReducedMotion();
  const seen = useRef(false);
  useEffect(() => {
    seen.current = true;
  }, []);
  const popProps = usePop(pop);
  const bumping = bump && seen.current && !still;
  return (
    <motion.span
      // A new key makes the badge start again, which is the bump.
      key={bump ? value : "count"}
      className={join(
        "box-border inline-block h-4 min-w-4 flex-none rounded-full px-1 text-center tabular-nums",
        "type-caption [font-weight:700]! tracking-normal",
        neutral ? "bg-text-2 text-bg" : "bg-accent text-on-accent",
        className,
      )}
      {...(bumping
        ? {
            initial: { scale: 0.7 },
            animate: { scale: 1 },
            transition: { duration: t.base, ease: t.spring },
          }
        : popProps)}
      {...rest}
    >
      {formatCount(value)}
    </motion.span>
  );
}

export type BadgedProps = HTMLAttributes<HTMLSpanElement> & {
  /** The dot or the count that sits on the corner. */
  badge: ReactNode;
  /** The ground cut out around the badge: glass, or the plain page. */
  ground?: "glass" | "plain";
  /** The badge is a count, which grows to the right as it gets wider. */
  count?: boolean;
};

/**
 * An icon or an icon box with a badge on its top right corner. The badge is
 * fixed by its left edge and takes no room, so a wider count pushes nothing.
 */
export function Badged({
  badge,
  ground = "glass",
  count,
  className,
  children,
  ...rest
}: BadgedProps) {
  return (
    <span
      className={join(
        "relative inline-flex",
        ground === "glass"
          ? "[--badge-ground:var(--glass-solid)]"
          : "[--badge-ground:var(--bg)]",
        className,
      )}
      {...rest}
    >
      {children}
      <span
        className={join(
          "absolute -top-1 flex [&>*]:[box-shadow:0_0_0_calc(var(--s-1)/2)_var(--badge-ground)]",
          count
            ? "left-[calc(100%-var(--s-3))]"
            : "left-[calc(100%-var(--s-1))]",
        )}
      >
        {badge}
      </span>
    </span>
  );
}
