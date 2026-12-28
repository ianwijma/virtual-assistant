import type { Bridge, ComposedCard } from "@heem/bridge";
import type { CardValues } from "@heem/ui";
import { useCallback, useEffect, useRef } from "react";

/** How long nothing changes on a card before the server is told. */
const restMs = 300;

type Waiting = { tell: () => void; timer: ReturnType<typeof setTimeout> };

/** Whether a card asks for a password: that leaves it with its button only. */
function hasPassword({ a2ui_messages }: ComposedCard): boolean {
  return a2ui_messages.some((message) =>
    (
      message as {
        createSurface?: { components?: { variant?: unknown }[] };
      }
    ).createSurface?.components?.some(({ variant }) => variant === "obscured"),
  );
}

/**
 * Tells the server what a person entered on a card before its button is pressed,
 * so that the assistant knows it when they just go on talking.
 */
export function useUnsentValues(bridge: Bridge) {
  const waiting = useRef(new Map<string, Waiting>());

  const drop = useCallback((cardId: string) => {
    clearTimeout(waiting.current.get(cardId)?.timer);
    waiting.current.delete(cardId);
  }, []);

  const changed = useCallback(
    (card: ComposedCard, values: CardValues) => {
      const { card_id, assistant } = card;
      drop(card_id);
      if (hasPassword(card)) return;
      const tell = () => {
        drop(card_id);
        bridge.send("a2ui.entered", {
          card_id,
          assistant,
          entered_values: values,
        });
      };
      waiting.current.set(card_id, { tell, timer: setTimeout(tell, restMs) });
    },
    [bridge, drop],
  );

  /** Tell what still waits now: words go out that may be about it. */
  const tellNow = useCallback(() => {
    for (const { tell } of [...waiting.current.values()]) tell();
  }, []);

  useEffect(() => {
    const all = waiting.current;
    return () => {
      for (const { timer } of all.values()) clearTimeout(timer);
      all.clear();
    };
  }, []);

  return { changed, drop, tellNow };
}
