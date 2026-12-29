import { motion } from "motion/react";
import { type InputHTMLAttributes, useEffect, useRef, useState } from "react";
import { useMotionTokens } from "../../motion";
import { FieldMessage } from "../field/Field";
import { Loader } from "../progress/Progress";
import { cx as join, useIsReducedMotion } from "../shared/hooks";
import { digitsOnly, waitingBox } from "./code";

export type CodeProps = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "value" | "defaultValue" | "onChange" | "type" | "maxLength"
> & {
  value?: string;
  defaultValue?: string;
  /** Called with the digits typed so far. */
  onValueChange?: (value: string) => void;
  /** Called once, when the last box is filled. */
  onComplete?: (value: string) => void;
  /** How many boxes. */
  length?: number;
  /** The code was wrong: all boxes get the danger outline and one short shake. */
  error?: boolean;
  /** One line under the boxes, for a wrong code. */
  message?: string;
  /** The code is being checked: the digits stay, the boxes pulse, nothing can be typed. */
  waiting?: boolean;
  waitingLabel?: string;
  /** Goes on the outer element. */
  className?: string;
};

// The caret shows only while the code has the focus.
function Caret() {
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  return (
    <motion.span
      aria-hidden
      className="hidden h-[1em] w-[var(--focus-ring)] bg-accent group-focus-within/code:block"
      // A blink that steps, not fades.
      animate={reduced ? undefined : { opacity: [1, 1, 0, 0] }}
      transition={{
        duration: t.slow * 2,
        times: [0, 0.5, 0.5, 1],
        ease: "linear",
        repeat: Number.POSITIVE_INFINITY,
      }}
    />
  );
}

/**
 * Six boxes for the code that signs in a device. One real input sits over
 * them, so typing, pasting and one-time-code autofill all work; the boxes show
 * what it holds.
 */
export function Code({
  value,
  defaultValue,
  onValueChange,
  onComplete,
  length = 6,
  error,
  message,
  waiting,
  waitingLabel = "Checking the code…",
  className,
  "aria-label": ariaLabel = "Code",
  ...rest
}: CodeProps) {
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  const [inner, setInner] = useState(digitsOnly(defaultValue ?? "", length));
  const current = value ?? inner;
  const waiter = waitingBox(current, length);

  // The code is complete once; typing a digit again after a wrong code asks anew.
  // A ref set before the call, so a second run of the effect (Strict Mode) sees it.
  const announced = useRef(false);
  const completeRef = useRef(onComplete);
  completeRef.current = onComplete;
  useEffect(() => {
    if (current.length === length) {
      if (announced.current) return;
      announced.current = true;
      completeRef.current?.(current);
    } else {
      announced.current = false;
    }
  }, [current, length]);

  return (
    // Never wider than its place, also where it is centred: the boxes shrink.
    <div className={join("flex max-w-full flex-col", className)}>
      <motion.div
        // The ring of the box that waits follows the focus of the input.
        className="group/code relative flex max-w-full gap-2"
        animate={{ x: error && !reduced ? [0, -8, 8, -4, 0] : 0 }}
        transition={{
          duration: t.slow,
          ease: t.ease,
          times: [0, 0.25, 0.6, 0.85, 1],
        }}
      >
        <input
          {...rest}
          type="text"
          inputMode="numeric"
          autoComplete="one-time-code"
          pattern="[0-9]*"
          value={current}
          disabled={rest.disabled || waiting}
          aria-label={ariaLabel}
          aria-invalid={error || undefined}
          // No maxLength: the browser would cut a paste like "123 456" before
          // the spaces are dropped. The length is applied after.
          onChange={(event) => {
            const next = digitsOnly(event.target.value, length);
            setInner(next);
            onValueChange?.(next);
          }}
          // Typing always goes on at the end, in the box that waits.
          onSelect={(event) => {
            const box = event.currentTarget;
            if (box.selectionStart !== box.value.length) {
              box.setSelectionRange(box.value.length, box.value.length);
            }
          }}
          className="absolute inset-y-[0] left-[0] z-10 w-full cursor-text bg-transparent text-transparent caret-transparent opacity-[0] outline-none"
        />
        {Array.from({ length }, (_, box) => {
          const digit = current[box];
          const isWaiting = box === waiter;
          return (
            <motion.span
              key={box}
              aria-hidden
              // Waiting: the boxes pulse between full and about half strength.
              animate={{
                opacity: waiting && !reduced ? [1, 0.45] : waiting ? 0.6 : 1,
              }}
              transition={
                waiting && !reduced
                  ? {
                      duration: t.slow * 3,
                      ease: t.ease,
                      repeat: Number.POSITIVE_INFINITY,
                      repeatType: "reverse",
                    }
                  : { duration: t.fast }
              }
              className={join(
                "grid h-[calc(var(--control-h-lg)+var(--s-1))] w-control min-w-[0] shrink grow-0 basis-auto place-items-center",
                "rounded-md border border-solid bg-control text-text caret-accent",
                "type-title [.compact_&]:type-heading tracking-[0]! [font-variant-numeric:tabular-nums]!",
                "outline-solid outline-focus transition-[border-color,outline-color,outline-offset] duration-fast ease-standard",
                // Wrong: a ring of 2 inside, over the border, in the danger colour.
                error
                  ? "border-danger outline-danger [outline-offset:calc(var(--focus-ring)*-1)]"
                  : isWaiting
                    ? "border-line outline-transparent outline-offset-focus group-focus-within/code:outline-accent"
                    : "border-line outline-transparent outline-offset-focus",
              )}
            >
              {digit ? (
                <motion.span
                  key={`${box}-${digit}`}
                  className="block"
                  // A typed digit pops in with the spring.
                  initial={{ opacity: 0, scale: reduced ? 1 : 0.5 }}
                  animate={{ opacity: 1, scale: 1 }}
                  transition={{ duration: t.base, ease: t.spring }}
                >
                  {digit}
                </motion.span>
              ) : isWaiting ? (
                <Caret />
              ) : null}
            </motion.span>
          );
        })}
      </motion.div>
      {/* The one line under the boxes keeps its room, so nothing below moves. */}
      <div className="flex min-h-[calc(var(--icon-sm)+var(--s-1))] items-center">
        {waiting ? (
          <span className="type-label flex items-center gap-2 text-text-2">
            <Loader
              tone="text"
              label="Checking"
              className="size-[calc(var(--icon-sm)+4px)]!"
            />
            {waitingLabel}
          </span>
        ) : error && message ? (
          <FieldMessage>{message}</FieldMessage>
        ) : null}
      </div>
    </div>
  );
}
