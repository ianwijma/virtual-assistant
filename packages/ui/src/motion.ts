import { motion } from "@heem/tokens/motion";
import { useReducedMotion } from "motion/react";

// The timings of @heem/tokens in the form Motion wants: seconds, and
// easings as four-number arrays. Reduced motion gives the reduced set.
export function useMotionTokens() {
  const reduced = useReducedMotion();
  const set = reduced ? motion.reduced : motion.full;
  const ease = [...set.ease] as [number, number, number, number];
  const spring = [...set.spring] as [number, number, number, number];
  return {
    instant: set.instant / 1000,
    fast: set.fast / 1000,
    base: set.base / 1000,
    slow: set.slow / 1000,
    ease,
    spring,
  };
}
