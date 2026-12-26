// What a person is doing with a card right now: a card must not change under a
// finger, or under words that are being typed.

import {
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";

/** The click of a press comes shortly after its release. */
const releaseMs = 50;
/** How long a changed card takes no press: one was meant for what stood there. */
const quietMs = 700;

export type CardInUse = {
  /** Words are being typed in it that are not sent yet. */
  holdsTypedWords: () => boolean;
  /** Something on it is pressed. */
  isPressed: () => boolean;
  /** Runs it now, or when what is pressed was let go. */
  whenReleased: (run: () => void) => void;
  /** Runs it now, or when nothing is pressed and no text field has the focus. */
  whenLeft: (run: () => void) => void;
  /** Its words changed or it moved: for a short moment no press counts. */
  takeNoPress: () => void;
};

/** The text field in the card that has the focus. */
function fieldInFocus(card: HTMLElement | null) {
  const active = document.activeElement;
  return card?.contains(active) === true &&
    (active instanceof HTMLTextAreaElement ||
      (active instanceof HTMLInputElement &&
        ["text", "email", "number", "search", "tel", "url"].includes(
          active.type,
        )))
    ? active
    : undefined;
}

/**
 * Follows what is done with a card. `onInUse` gets the card's state of use
 * while it is drawn, and nothing once it is not. The handlers go on its frame.
 */
export function useCardInUse(
  card: RefObject<HTMLElement | null>,
  onInUse?: (inUse: CardInUse | undefined) => void,
) {
  const [follow] = useState(() => {
    let presses = 0;
    let quietUntil = 0;
    let newestPress: { isTooEarly: boolean } | undefined;
    let waiting: { isReady: () => boolean; run: () => void }[] = [];
    const isQuiet = () => performance.now() < quietUntil;
    const isReleased = () => presses === 0;
    const isLeft = () => isReleased() && !fieldInFocus(card.current);
    const runReady = (all = false) => {
      const now = waiting;
      waiting = [];
      for (const one of now) {
        if (all || one.isReady()) one.run();
        else waiting.push(one);
      }
    };
    const runWhen = (isReady: () => boolean) => (run: () => void) => {
      if (isReady()) run();
      else waiting.push({ isReady, run });
    };
    /** A press lasts until `isItsEnd`, wherever on the screen that is. */
    const pressStarts = (
      ends: readonly string[],
      isItsEnd: (event: Event) => boolean,
    ) => {
      presses += 1;
      const press = { isTooEarly: isQuiet() };
      newestPress = press;
      const end = (event: Event) => {
        if (event.type !== "blur" && !isItsEnd(event)) return;
        for (const type of [...ends, "blur"])
          window.removeEventListener(type, end, type !== "blur");
        setTimeout(() => {
          presses -= 1;
          // Its click has been. The next one can come without a press, as from
          // a screen reader.
          if (newestPress === press) newestPress = undefined;
          runReady();
        }, releaseMs);
      };
      // The blur of the window itself, not that of a field in it.
      for (const type of [...ends, "blur"])
        window.addEventListener(type, end, type !== "blur");
    };
    const inUse: CardInUse = {
      holdsTypedWords: () => Boolean(fieldInFocus(card.current)?.value),
      isPressed: () => !isReleased(),
      whenReleased: runWhen(isReleased),
      whenLeft: runWhen(isLeft),
      takeNoPress: () => {
        quietUntil = performance.now() + quietMs;
      },
    };
    const handlers = {
      onPointerDownCapture: ({ pointerId, button }: PointerEvent) => {
        // Another button presses nothing, and its menu can hide its release.
        if (button !== 0) return;
        pressStarts(
          ["pointerup", "pointercancel"],
          (event) => (event as globalThis.PointerEvent).pointerId === pointerId,
        );
      },
      onKeyDownCapture: ({ key, repeat }: KeyboardEvent) => {
        if ((key === " " || key === "Enter") && !repeat)
          pressStarts(
            ["keyup"],
            (event) => (event as globalThis.KeyboardEvent).key === key,
          );
      },
      onClickCapture: (event: MouseEvent) => {
        if (isQuiet() || newestPress?.isTooEarly) {
          event.preventDefault();
          event.stopPropagation();
        }
        newestPress = undefined;
      },
      onBlur: () => void setTimeout(() => runReady()),
    };
    const runAll = () => {
      // One that runs can add another.
      while (waiting.length > 0) runReady(true);
    };
    return { inUse, handlers, runAll };
  });
  const onInUseRef = useRef(onInUse);
  onInUseRef.current = onInUse;
  useEffect(() => {
    onInUseRef.current?.(follow.inUse);
    return () => {
      onInUseRef.current?.(undefined);
      follow.runAll();
    };
  }, [follow]);
  return follow;
}
