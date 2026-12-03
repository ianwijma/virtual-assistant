import {
  type RefObject,
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useMotionTokens } from "../../motion";

/** Joins the class names that are set. */
export function cx(...parts: (string | false | null | undefined)[]) {
  return parts.filter(Boolean).join(" ");
}

/**
 * A value that is either controlled (`value` is given) or kept here from
 * `defaultValue`, as React's own inputs do.
 */
export function useControlled<T>(
  value: T | undefined,
  defaultValue: T,
  onChange?: (next: T) => void,
): [T, (next: T) => void] {
  const [own, setOwn] = useState(defaultValue);
  const controlled = value !== undefined;
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const set = useCallback(
    (next: T) => {
      if (!controlled) setOwn(next);
      onChangeRef.current?.(next);
    },
    [controlled],
  );
  return [controlled ? value : own, set];
}

/** The reduced set of motion tokens has no fast timing at all. */
export function useIsReducedMotion() {
  return useMotionTokens().fast === 0;
}

export type Box = { x: number; y: number; width: number; height: number };

/**
 * The place of the chosen part inside its group, for the one piece of ground
 * that slides from part to part. It measures after every commit (a new
 * chosen part, reordered parts, changed content) and whenever the group is
 * resized, and sets state only when the box really differs.
 */
export function useChosenBox(
  group: RefObject<HTMLElement | null>,
  chosenSelector: string,
): Box | null {
  const [box, setBox] = useState<Box | null>(null);
  const measure = useCallback(() => {
    const chosen = group.current?.querySelector<HTMLElement>(chosenSelector);
    const next = chosen
      ? {
          x: chosen.offsetLeft,
          y: chosen.offsetTop,
          width: chosen.offsetWidth,
          height: chosen.offsetHeight,
        }
      : null;
    setBox((current) =>
      current === next ||
      (current &&
        next &&
        current.x === next.x &&
        current.y === next.y &&
        current.width === next.width &&
        current.height === next.height)
        ? current
        : next,
    );
  }, [group, chosenSelector]);
  // No dependency list: every commit may have moved the parts.
  useLayoutEffect(measure);
  useLayoutEffect(() => {
    const root = group.current;
    if (!root) return;
    const observer = new ResizeObserver(measure);
    observer.observe(root);
    return () => observer.disconnect();
  }, [group, measure]);
  return box;
}
