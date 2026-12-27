import { useCallback, useEffect, useRef } from "react";
import { type CardPress, pressWaitMs } from "./conversationPeer";

type WaitingPress = { pressId: string; timer: ReturnType<typeof setTimeout> };

/**
 * The presses on cards that the mirror passed on and the owner did not take
 * yet: one for each card. The owner's window may load or hang, so a press that
 * nobody takes in time is given back to the person.
 */
export function usePassedPresses() {
  const waiting = useRef(new Map<string, WaitingPress>());
  const count = useRef(0);

  /** Passes a press on. A second one while the first is under way does nothing. */
  const pass = useCallback(
    (
      cardId: string,
      send: (press: CardPress) => void,
      onNotTaken: () => void,
    ) => {
      if (waiting.current.has(cardId)) return;
      count.current += 1;
      const pressedAt = Date.now();
      const pressId = `${pressedAt}-${count.current}`;
      const timer = setTimeout(() => {
        waiting.current.delete(cardId);
        onNotTaken();
      }, pressWaitMs);
      waiting.current.set(cardId, { pressId, timer });
      send({ pressId, pressedAt });
    },
    [],
  );

  const taken = useCallback((pressId: string) => {
    for (const [cardId, press] of waiting.current) {
      if (press.pressId !== pressId) continue;
      clearTimeout(press.timer);
      waiting.current.delete(cardId);
    }
  }, []);

  const drop = useCallback(() => {
    for (const { timer } of waiting.current.values()) clearTimeout(timer);
    waiting.current.clear();
  }, []);
  useEffect(() => drop, [drop]);

  return { pass, taken, drop };
}
