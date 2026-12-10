import { useEffect, useRef } from "react";

/**
 * The figure grows in from the top when it mounts: the reverse of the fold.
 * About 240 ms, ease-out, and none with reduced motion.
 */
export function useUnfold<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  useEffect(() => {
    const element = ref.current;
    if (!element || typeof element.animate !== "function") return;
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const animation = element.animate(
      [
        {
          opacity: 0,
          transform: "translateY(-32px) scale(0.4)",
          transformOrigin: "top center",
        },
        {
          opacity: 1,
          transform: "translateY(0) scale(1)",
          transformOrigin: "top center",
        },
      ],
      { duration: 240, easing: "ease-out" },
    );
    return () => animation.cancel();
  }, []);
  return ref;
}
