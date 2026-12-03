import { motion } from "motion/react";
import { type ReactNode, useRef, useState } from "react";
import { useMotionTokens } from "../../motion";
import { cx, useIsReducedMotion } from "../shared/hooks";

type Leaving = { words: string; id: number };

/**
 * The words that were in a field slide out as a COPY, after the field itself
 * has been emptied at once. Nothing waits on it, so new typing is never lost.
 */
export function useLeavingWords() {
  const reduced = useIsReducedMotion();
  const [leaving, setLeaving] = useState<Leaving | null>(null);
  const count = useRef(0);
  const start = (words: string) => {
    if (reduced || words === "") return;
    count.current += 1;
    setLeaving({ words, id: count.current });
  };
  const copy = (className?: string): ReactNode =>
    leaving ? (
      <LeavingWords
        key={leaving.id}
        words={leaving.words}
        className={className}
        onDone={() =>
          setLeaving((now) => (now?.id === leaving.id ? null : now))
        }
      />
    ) : null;
  return { start, copy };
}

function LeavingWords({
  words,
  className,
  onDone,
}: {
  words: string;
  className?: string;
  onDone: () => void;
}) {
  const t = useMotionTokens();
  return (
    <motion.span
      aria-hidden="true"
      initial={{ opacity: 1, x: 0 }}
      animate={{ opacity: 0, x: 8 }}
      transition={{ duration: t.fast, ease: t.ease }}
      onAnimationComplete={onDone}
      className={cx(
        "pointer-events-none absolute inset-[0px] flex items-center",
        className,
      )}
    >
      <span className="min-w-[0] flex-1 truncate">{words}</span>
    </motion.span>
  );
}
