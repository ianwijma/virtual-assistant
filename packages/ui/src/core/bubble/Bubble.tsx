import { type HTMLMotionProps, motion } from "motion/react";
import type { HTMLAttributes, ReactNode } from "react";
import { useMotionTokens } from "../../motion";
import { cx, useIsReducedMotion } from "../shared/hooks";
import { Glass } from "../surface/Surface";

export type ChatTextSize = "small" | "medium" | "large";

export type ChatProps = HTMLAttributes<HTMLDivElement> & {
  /** The text of the chat: 13, 15 or 17, and 12, 13 or 15 when compact. */
  textSize?: ChatTextSize;
};

// The size sets the font and the padding of every bubble in the column.
const sizes: Record<ChatTextSize, string> = {
  small:
    "[--bubble-font:var(--type-label)] [--bubble-pad:var(--s-2)_var(--s-3)]",
  medium:
    "[--bubble-font:var(--type-body)] [--bubble-pad:var(--s-2)_var(--s-3)]",
  large:
    "[--bubble-font:var(--type-heading)] [--bubble-pad:var(--s-3)_var(--s-4)] [&>[data-side]]:[font-weight:400]!",
};

/** The column of bubbles. A change of side gets a little more room. */
export function Chat({ textSize = "medium", className, ...rest }: ChatProps) {
  return (
    <div
      className={cx(
        "flex min-w-[0] flex-col gap-1",
        sizes[textSize],
        "[&>[data-side=assistant]+[data-side=me]]:mt-2 [&>[data-side=me]+[data-side=assistant]]:mt-2",
        className,
      )}
      {...rest}
    />
  );
}

export type BubbleProps = Omit<HTMLMotionProps<"div">, "children"> & {
  /** The assistant's is on the left, the person's on the right in the accent. */
  side?: "assistant" | "me";
  /** The assistant is thinking: three dots. */
  waiting?: boolean;
  /** The message did not go: a solid ground with a danger edge. */
  error?: boolean;
  /** Words already said while the assistant is still speaking, in the second colour. */
  said?: ReactNode;
  /** The bubble arrives from the corner on its own side. */
  arriving?: boolean;
  children?: ReactNode;
};

// One ground only: a bubble that did not go replaces the ground of its side.
const grounds = {
  assistant: "bg-control text-text",
  me: "bg-accent text-on-accent",
  error: "bg-glass-solid text-text border border-solid border-danger",
};

/** A chat bubble. */
export function Bubble({
  side = "assistant",
  waiting,
  error,
  said,
  arriving,
  className,
  children,
  ...rest
}: BubbleProps) {
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  return (
    <motion.div
      data-side={side}
      initial={arriving ? { opacity: 0, scale: still ? 1 : 0.6 } : false}
      animate={{ opacity: 1, scale: 1 }}
      transition={{ duration: t.base, ease: t.spring }}
      style={{ transformOrigin: side === "me" ? "100% 100%" : "0 100%" }}
      role={waiting ? "status" : undefined}
      aria-label={waiting ? "Waiting for the assistant" : undefined}
      className={cx(
        "max-w-[80%] rounded-md [overflow-wrap:anywhere]",
        "[font:var(--bubble-font,var(--type-body))] [padding:var(--bubble-pad,var(--s-2)_var(--s-3))]",
        side === "me" ? "self-end" : "self-start",
        error ? grounds.error : side === "me" ? grounds.me : grounds.assistant,
        waiting && "flex h-[calc(var(--s-4)+var(--s-3))] items-center gap-1",
        className,
      )}
      {...rest}
    >
      {waiting ? (
        <>
          <Dot place={0} />
          <Dot place={1} />
          <Dot place={2} />
        </>
      ) : (
        <>
          {said ? <span className="text-text-2">{said} </span> : null}
          {children}
        </>
      )}
    </motion.div>
  );
}

// The dots pulse one after another. With reduced motion they stand still.
function Dot({ place }: { place: number }) {
  const still = useIsReducedMotion();
  return (
    <motion.i
      aria-hidden="true"
      className="block size-2 rounded-full bg-text-2"
      initial={{ opacity: still ? 0.7 : 0.35 }}
      animate={
        still
          ? { opacity: 0.7 }
          : { opacity: [0.35, 1, 0.35, 0.35], y: [0, -2, 0, 0] }
      }
      transition={
        still
          ? { duration: 0 }
          : {
              duration: 1.2,
              ease: "easeInOut",
              times: [0, 0.35, 0.7, 1],
              repeat: Number.POSITIVE_INFINITY,
              delay: place * 0.16,
            }
      }
    />
  );
}

export type BubbleTimeProps = HTMLAttributes<HTMLSpanElement> & {
  /** The side of the bubble above it. */
  side?: "assistant" | "me";
  /** The note of a bubble that was not sent: "Not sent. Try again". */
  error?: boolean;
};

/** The time under a bubble, on its side. */
export function BubbleTime({
  side = "assistant",
  error,
  className,
  ...rest
}: BubbleTimeProps) {
  return (
    <span
      className={cx(
        "type-caption",
        side === "me" ? "self-end" : "self-start",
        error
          ? "rounded-xs bg-glass-solid px-2 py-[1px] text-danger [font-weight:600]!"
          : "px-1 text-text-2",
        className,
      )}
      {...rest}
    />
  );
}

export type LiveLineProps = HTMLAttributes<HTMLDivElement> & {
  /** The words already said, in the second colour. */
  said?: ReactNode;
};

/** The live line of a call: one glass strip with the words being heard. */
export function LiveLine({
  said,
  className,
  children,
  ...rest
}: LiveLineProps) {
  return (
    <Glass
      className={cx(
        "type-body px-4 py-3 text-center text-text [font-weight:500]!",
        className,
      )}
      {...rest}
    >
      {said ? <span className="text-text-2">{said} </span> : null}
      {children}
    </Glass>
  );
}
