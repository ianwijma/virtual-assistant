import { motion } from "@heem/tokens/motion";
import {
  createContext,
  createElement,
  type ReactNode,
  useContext,
  useSyncExternalStore,
} from "react";

// The app's own choice of reduced motion (the class `reduced-motion` on the
// page). The operating system's choice is read by useSystemReducedMotion.
const ReducedMotionContext = createContext(false);

export function ReducedMotionProvider(props: {
  reduced: boolean;
  children?: ReactNode;
}) {
  return createElement(
    ReducedMotionContext.Provider,
    { value: props.reduced },
    props.children,
  );
}

const query = "(prefers-reduced-motion: reduce)";

function subscribe(onChange: () => void) {
  const list = window.matchMedia(query);
  list.addEventListener("change", onChange);
  return () => list.removeEventListener("change", onChange);
}

// The operating system's choice. It follows a change while the app runs.
function useSystemReducedMotion(): boolean {
  return useSyncExternalStore(
    subscribe,
    () => window.matchMedia(query).matches,
    () => false,
  );
}

// The timings of @heem/tokens in the form Motion wants: seconds, and
// easings as four-number arrays. The reduced set is used when the app or
// the operating system asks for reduced motion.
export function useMotionTokens() {
  const fromApp = useContext(ReducedMotionContext);
  const fromSystem = useSystemReducedMotion();
  const set = fromApp || fromSystem ? motion.reduced : motion.full;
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
