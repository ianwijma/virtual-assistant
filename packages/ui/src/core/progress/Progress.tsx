import { type HTMLMotionProps, motion } from "motion/react";
import type { HTMLAttributes } from "react";
import { useMotionTokens } from "../../motion";
import { cx as join, useIsReducedMotion } from "../shared/hooks";

// How long a wait lasts before the line shows (progress.css: --wait-delay, needs a token).
const WAIT_DELAY = 0.5;

type RootProps = Omit<HTMLAttributes<HTMLDivElement>, "children">;
type MotionRootProps = Omit<HTMLMotionProps<"div">, "children">;

/** The thin line under the top bar while the server is waited for. */
export function WaitLine({
  still,
  className,
  ...rest
}: MotionRootProps & {
  /** Stand still instead of sweeping. Reduced motion does this too. */
  still?: boolean;
}) {
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  const standing = still || reduced;
  return (
    <motion.div
      role="progressbar"
      aria-label="Waiting for the server"
      // Nothing shows until the wait has lasted about half a second.
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0, transition: { duration: t.fast, ease: t.ease } }}
      transition={{ delay: WAIT_DELAY, duration: 0.001 }}
      className={join(
        "relative h-[calc(var(--s-1)-1px)] w-full overflow-hidden bg-line",
        className,
      )}
      {...rest}
    >
      <motion.div
        className="absolute inset-y-[0] left-[0] w-[38%] rounded-xs bg-accent"
        animate={standing ? undefined : { x: ["-100%", "263%"] }}
        transition={{
          duration: 1.4,
          ease: t.ease,
          repeat: Number.POSITIVE_INFINITY,
        }}
      />
    </motion.div>
  );
}

/** A small ring that turns. It keeps turning with reduced motion: it is how a wait is told. */
export function Loader({
  large,
  tone = "accent",
  label = "Loading",
  className,
  ...rest
}: MotionRootProps & {
  large?: boolean;
  /** `text` for a ring inside a line of words. */
  tone?: "accent" | "text";
  label?: string;
}) {
  return (
    <motion.div
      role="status"
      aria-label={label}
      animate={{ rotate: 360 }}
      transition={{
        duration: 0.8,
        ease: "linear",
        repeat: Number.POSITIVE_INFINITY,
      }}
      className={join(
        "block shrink-0 rounded-full border-solid",
        large ? "size-control-sm border-[3px]" : "size-icon-sm border-2",
        tone === "accent"
          ? "border-text/18 border-t-accent"
          : "border-text/25 border-t-text",
        className,
      )}
      {...rest}
    />
  );
}

/** The dots of a set-up: done is filled, now is longer, to come is an open ring. */
export function Steps({
  count,
  current,
  className,
  ...rest
}: RootProps & {
  count: number;
  /** The step now, counted from 0. */
  current: number;
}) {
  return (
    <div
      role="img"
      aria-label={`Step ${current + 1} of ${count}`}
      className={join("flex items-center justify-center gap-2", className)}
      {...rest}
    >
      {Array.from({ length: count }, (_, step) => (
        <i
          key={step}
          // The width changes at once; only the colours move.
          className={join(
            "box-border block h-2 rounded-full border-[1.5px] border-solid transition-colors duration-base ease-standard",
            step === current ? "w-6" : "w-2",
            step <= current
              ? "border-accent bg-accent"
              : "border-text-3 bg-transparent",
          )}
        />
      ))}
    </div>
  );
}

/** A bar with a known amount, in percent. `from` starts it later, for a part of a longer one. */
export function Bar({
  value,
  from = 0,
  thin,
  label,
  className,
  ...rest
}: RootProps & {
  value: number;
  from?: number;
  thin?: boolean;
  label: string;
}) {
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={from + value}
      className={join(
        "relative w-full overflow-hidden rounded-[var(--s-1)] bg-text/10",
        thin ? "h-1" : "h-2",
        className,
      )}
      {...rest}
    >
      <i
        className="absolute inset-y-[0] rounded-[inherit] bg-accent transition-[width] duration-base ease-standard"
        style={{ left: `${from}%`, width: `${value}%` }}
      />
    </div>
  );
}

const defaultLevels = [30, 70, 45, 100, 60, 85, 40, 65, 35];
const restHeight = "20%";

/** The level of a voice as small bars. At rest low and grey; speaking they are in the accent and move. */
export function LevelBars({
  speaking,
  heights = defaultLevels,
  className,
  ...rest
}: RootProps & {
  speaking?: boolean;
  /** Each bar's height in percent while speaking. */
  heights?: number[];
}) {
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  const moving = speaking && !reduced;
  return (
    <div
      role="img"
      aria-label={speaking ? "Speaking" : "Quiet"}
      className={join(
        "flex h-icon items-center gap-[calc(var(--s-1)-1px)]",
        className,
      )}
      {...rest}
    >
      {heights.map((height, bar) => (
        <motion.i
          key={bar}
          className={join(
            "block w-[calc(var(--s-1)-1px)] rounded-full transition-colors duration-fast ease-standard",
            speaking ? "bg-accent" : "bg-text-3",
          )}
          initial={false}
          animate={{
            height: speaking
              ? moving
                ? [restHeight, `${height}%`]
                : `${height}%`
              : restHeight,
          }}
          transition={
            moving
              ? {
                  duration: bar % 3 === 0 ? 0.84 : bar % 2 === 0 ? 0.56 : 0.7,
                  ease: "easeInOut",
                  repeat: Number.POSITIVE_INFINITY,
                  repeatType: "reverse",
                  delay: bar % 3 === 0 ? -0.42 : bar % 2 === 0 ? -0.2 : 0,
                }
              : { duration: t.base, ease: t.ease }
          }
        />
      ))}
    </div>
  );
}

export type TimingPart = {
  /** How long the part took; its width follows. */
  time: number;
  tone?: "quick" | "middle" | "slowest";
};

const timingTones = {
  quick: "bg-text/16",
  middle: "bg-text/28",
  slowest: "bg-accent",
};

/** One thin bar for a request, cut in parts as wide as their time. */
export function TimingStrip({
  parts,
  label = "How long each part took",
  className,
  ...rest
}: RootProps & { parts: TimingPart[]; label?: string }) {
  return (
    <div
      role="img"
      aria-label={label}
      className={join("flex h-1 gap-px", className)}
      {...rest}
    >
      {parts.map((part, position) => (
        <i
          key={position}
          className={join(
            "block min-w-px rounded-xs",
            timingTones[part.tone ?? "quick"],
          )}
          style={{ flex: part.time }}
        />
      ))}
    </div>
  );
}
