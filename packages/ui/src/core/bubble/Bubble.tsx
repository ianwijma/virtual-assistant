import { animate, type HTMLMotionProps, motion } from "motion/react";
import {
  type HTMLAttributes,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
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

// The film shows one word every 210 ms, and the answer settles into one
// colour 700 ms after the last word.
const wordMs = 210;
const settleMs = 700;

function plainText(node: ReactNode): string | null {
  if (node === undefined || node === null || node === false) return "";
  return typeof node === "string" || typeof node === "number"
    ? String(node)
    : null;
}

/**
 * The words of an answer, shown one by one as they are said. The two last
 * words are in the main colour, the ones before in the second colour; then
 * everything settles. Words already `said` stay in the second colour.
 */
function Words({
  said,
  text,
  started,
  onDone,
}: {
  said: string;
  text: string;
  started: boolean;
  onDone: () => void;
}) {
  const words = [
    ...said
      .split(/\s+/)
      .filter(Boolean)
      .map((word) => ({ word, said: true })),
    ...text
      .split(/\s+/)
      .filter(Boolean)
      .map((word) => ({ word, said: false })),
  ];
  const [heard, setHeard] = useState(0);
  const [settled, setSettled] = useState(false);
  const done = useRef(onDone);
  done.current = onDone;
  const count = words.length;
  useEffect(() => {
    if (!started) return;
    if (heard < count) {
      // The first word shows at once; the others follow one word step apart.
      const timer = setTimeout(
        () => setHeard(heard + 1),
        heard === 0 ? 0 : wordMs,
      );
      return () => clearTimeout(timer);
    }
    // The earlier words settle one word step plus the settle delay after the
    // last word shows.
    const timer = setTimeout(() => {
      setSettled(true);
      done.current();
    }, wordMs + settleMs);
    return () => clearTimeout(timer);
  }, [started, heard, count]);
  return (
    <>
      {words.map((one, index) => (
        <span key={`${index}-${one.word}`}>
          <span
            className={cx(
              "transition-[opacity,color] duration-fast ease-standard",
              index < heard ? "opacity-100" : "opacity-0",
              one.said || (!settled && index <= heard - 3) ? "text-text-2" : "",
            )}
          >
            {one.word}
          </span>
          {index < count - 1 ? " " : null}
        </span>
      ))}
    </>
  );
}

/**
 * A chat bubble. When `waiting` turns off, the dots fade, the bubble grows to
 * the size of the answer, and the words appear as they are said. Bubbles
 * above slide to make room. Reduced motion only fades the answer in.
 */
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
  const element = useRef<HTMLDivElement>(null);
  // "dots" until the answer has taken over; it takes over after the dots fade.
  const [phase, setPhase] = useState<"dots" | "answer">(
    waiting ? "dots" : "answer",
  );
  // The answer is showing its words one by one: waiting for the growth, then running.
  const [revealing, setRevealing] = useState(false);
  const [grown, setGrown] = useState(false);
  // The dots have just turned into the answer: it fades in.
  const [changed, setChanged] = useState(false);
  const from = useRef<{ width: number; height: number } | null>(null);
  const showDots = waiting || phase === "dots";
  const dotsFading = !waiting && phase === "dots";

  // Only a change of `waiting` starts the change.
  useEffect(() => {
    if (waiting) {
      setPhase("dots");
      setRevealing(false);
      setChanged(false);
      return;
    }
    if (phase === "answer") return;
    const node = element.current;
    const turn = () => {
      if (node && !still) {
        from.current = { width: node.offsetWidth, height: node.offsetHeight };
      }
      setGrown(still);
      setChanged(true);
      setRevealing(!still);
      setPhase("answer");
    };
    const timer = setTimeout(turn, t.fast * 1000);
    return () => clearTimeout(timer);
  }, [waiting]);

  // The bubble grows from the size of the dots to the size of the answer.
  useLayoutEffect(() => {
    const box = from.current;
    from.current = null;
    const node = element.current;
    if (phase !== "answer" || !box || !node) return;
    const width = node.offsetWidth;
    const height = node.offsetHeight;
    node.style.overflow = "hidden";
    // Motion renders its values in a later frame than the one that resolves
    // the animation, so animating `width` on the node itself would write the
    // last size after it is cleared. Write the sizes here instead.
    const run = animate(0, 1, {
      duration: t.base,
      ease: t.ease,
      onUpdate: (progress) => {
        node.style.width = `${box.width + (width - box.width) * progress}px`;
        node.style.height = `${box.height + (height - box.height) * progress}px`;
      },
    });
    run.then(() => {
      node.style.width = "";
      node.style.height = "";
      node.style.overflow = "";
      setGrown(true);
    });
    return () => {
      // A stopped animation never resolves, so clear the sizes here too.
      run.stop();
      node.style.width = "";
      node.style.height = "";
      node.style.overflow = "";
    };
  }, [phase]);

  const answer = plainText(children);
  const saidText = plainText(said);
  const plain = answer !== null && saidText !== null;
  const words = revealing && plain;
  // Reduced motion, or an answer that is more than text, only fades in.
  const fadeIn = changed && (still || !plain);
  return (
    <motion.div
      ref={element}
      data-side={side}
      initial={arriving ? { opacity: 0, scale: still ? 1 : 0.6 } : false}
      animate={{ opacity: 1, scale: 1 }}
      layout={still ? false : "position"}
      transition={{
        duration: t.base,
        ease: t.spring,
        layout: { duration: t.base, ease: t.ease },
      }}
      style={{ transformOrigin: side === "me" ? "100% 100%" : "0 100%" }}
      role={waiting ? "status" : undefined}
      aria-label={waiting ? "Waiting for the assistant" : undefined}
      className={cx(
        "max-w-[80%] rounded-md [overflow-wrap:anywhere]",
        "[font:var(--bubble-font,var(--type-body))] [padding:var(--bubble-pad,var(--s-2)_var(--s-3))]",
        side === "me" ? "self-end" : "self-start",
        error ? grounds.error : side === "me" ? grounds.me : grounds.assistant,
        showDots && "flex h-[calc(var(--s-4)+var(--s-3))] items-center gap-1",
        className,
      )}
      {...rest}
    >
      {showDots ? (
        <motion.span
          key="dots"
          aria-hidden="true"
          className="flex items-center gap-1"
          animate={{ opacity: dotsFading ? 0 : 1 }}
          transition={{ duration: t.fast, ease: t.ease }}
        >
          <Dot place={0} />
          <Dot place={1} />
          <Dot place={2} />
        </motion.span>
      ) : words ? (
        <Words
          said={saidText}
          text={answer}
          started={grown}
          onDone={() => setRevealing(false)}
        />
      ) : (
        <motion.span
          key="answer"
          initial={fadeIn ? { opacity: 0 } : false}
          animate={{ opacity: 1 }}
          transition={{ duration: still ? t.base : t.fast, ease: t.ease }}
        >
          {said ? <span className="text-text-2">{said} </span> : null}
          {children}
        </motion.span>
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
