import { useEffect, useState } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import type { CardDetail } from "./cardDetail";

/** What decides beside the cards themselves whether they show. */
export type CardSurroundings = {
  /** The computer is locked: no card shows, and none times out. */
  locked: boolean;
  /** The person has the Timers area in front of them. */
  timers_in_sight: boolean;
  /** How much a card shows: less while the screen is shared. */
  detail: CardDetail;
};

/** What the desktop says of the lock and of the main window. */
export function useCardSurroundings(): CardSurroundings {
  const { cards } = usePlatform();
  const [surroundings, setSurroundings] = useState<CardSurroundings>({
    locked: false,
    timers_in_sight: false,
    // No card until the desktop says it: the person may have chosen that none
    // shows.
    detail: cards ? "nothing" : "everything",
  });
  useEffect(
    () =>
      cards?.watchSurroundings(setSurroundings, () =>
        // It never says it: better a card without its text than none.
        setSurroundings((now) => ({ ...now, detail: "who" })),
      ),
    [cards],
  );
  return surroundings;
}

/**
 * The window with the areas (the launcher, or the main window where that has
 * them) tells the desktop whether the person has its Timers area in front of
 * them: it is open, and the window has the focus. Returns the same.
 */
export function useTimersInSight(timersOpen: boolean): boolean {
  const { cards } = usePlatform();
  const [focused, setFocused] = useState(() => document.hasFocus());
  useEffect(() => {
    const on = () => setFocused(true);
    const off = () => setFocused(false);
    window.addEventListener("focus", on);
    window.addEventListener("blur", off);
    return () => {
      window.removeEventListener("focus", on);
      window.removeEventListener("blur", off);
    };
  }, []);
  const inSight = timersOpen && focused;
  useEffect(() => {
    if (cards?.apart) cards.tellTimersInSight(inSight);
  }, [cards, inSight]);
  return inSight;
}
