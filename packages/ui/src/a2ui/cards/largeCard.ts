// A card that was asked for shows large for a while and then folds into a row.

import {
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useIsReducedMotion } from "../../core/shared/hooks";
import type { A2uiMessage } from "../A2uiScreen";

/** The ready-made cards that have a large form. */
const largeKinds = new Set([
  "TimerCard",
  "AlarmCard",
  "ReminderCard",
  "Checklist",
  "Note",
  "EmailCard",
]);

/** What may stand around the one card: its place and words about it. */
const around = new Set([
  "Row",
  "Column",
  "Card",
  "Text",
  "Label",
  "Icon",
  "Divider",
]);

/**
 * Whether a composed card is one thing that can show large. One that holds
 * several, or something to fill in or press, keeps its form.
 */
export function canShowLarge(messages: readonly A2uiMessage[]): boolean {
  const kinds = messages.flatMap((message) => {
    const created = message.createSurface as
      | { components?: { component?: string }[] }
      | undefined;
    return (created?.components ?? []).map((part) => part.component ?? "");
  });
  return (
    kinds.filter((kind) => largeKinds.has(kind)).length === 1 &&
    kinds.every((kind) => largeKinds.has(kind) || around.has(kind))
  );
}

/** True while a person can see some of the element. */
export function useInSight(element: RefObject<HTMLElement | null>): boolean {
  const [inView, setInView] = useState(
    () => typeof IntersectionObserver === "undefined",
  );
  const [awake, setAwake] = useState(
    () => document.visibilityState === "visible",
  );
  useEffect(() => {
    const look = () => setAwake(document.visibilityState === "visible");
    look();
    document.addEventListener("visibilitychange", look);
    return () => document.removeEventListener("visibilitychange", look);
  }, []);
  useEffect(() => {
    const node = element.current;
    if (!node || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver((seen) => {
      setInView(seen.at(-1)?.isIntersecting ?? false);
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, [element]);
  return inView && awake;
}

/** Words typed in the card that are not sent yet: folding would lose them. */
function holdsTypedWords(card: HTMLElement | null): boolean {
  const active = document.activeElement;
  return (
    card?.contains(active) === true &&
    (active instanceof HTMLTextAreaElement ||
      (active instanceof HTMLInputElement && active.type === "text")) &&
    active.value !== ""
  );
}

const tickMs = 250;

/**
 * The time of a large card: `onOver` is called once it was in sight for so long
 * without a touch. `touched` starts the time again. `leftMs` outlives the
 * drawing, so a card that is shown again goes on where it was.
 */
export function useLargeTime({
  card,
  running,
  milliseconds,
  leftMs,
  onOver,
}: {
  card: RefObject<HTMLElement | null>;
  running: boolean;
  milliseconds: number;
  leftMs: { current: number };
  onOver: () => void;
}): { touched: () => void } {
  const over = useRef(onOver);
  over.current = onOver;
  useEffect(() => {
    if (!running) return;
    let last = performance.now();
    const timer = setInterval(() => {
      const now = performance.now();
      leftMs.current -= now - last;
      last = now;
      if (leftMs.current > 0 || holdsTypedWords(card.current)) return;
      clearInterval(timer);
      over.current();
    }, tickMs);
    return () => clearInterval(timer);
  }, [running, card, leftMs]);
  return {
    touched: () => {
      leftMs.current = milliseconds;
    },
  };
}

const foldMs = 240;

/** The card grows to its large form, and folds back, in its place. */
export function useGrowAndFold(
  card: RefObject<HTMLElement | null>,
  large: boolean,
) {
  const still = useIsReducedMotion();
  const before = useRef<{ large: boolean; height: number }>(undefined);
  useLayoutEffect(() => {
    const node = card.current;
    if (!node) return;
    const was = before.current;
    const height = node.offsetHeight;
    before.current = { large, height };
    if (!was || was.large === large || still || !node.animate) return;
    const animation = node.animate(
      [
        { height: `${was.height}px`, overflow: "clip" },
        { height: `${height}px`, overflow: "clip" },
      ],
      { duration: foldMs, easing: "ease-out" },
    );
    return () => animation.cancel();
  }, [card, large, still]);
  // The height just before a change, as its words may have grown meanwhile.
  useEffect(() => {
    const node = card.current;
    if (!node || typeof ResizeObserver === "undefined") return;
    const sizes = new ResizeObserver(() => {
      if (before.current && node.getAnimations?.().length === 0) {
        before.current.height = node.offsetHeight;
      }
    });
    sizes.observe(node);
    return () => sizes.disconnect();
  }, [card]);
}
