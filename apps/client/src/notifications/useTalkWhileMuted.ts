import { useEffect, useRef } from "react";
import { onDesktopEvent } from "../settings/desktopEvent";
import type { MutedCard } from "./cardShelf";

/** The event of `TALK_WHILE_MUTED_EVENT` of the desktop. */
const TALK_WHILE_MUTED_EVENT = "heem-listening:talk-while-muted";

/** One id: a second try to talk replaces the card, it adds none. */
const mutedCardId = "microphone-muted";

/**
 * Shows a card when a person wants to talk (the push-to-talk key, or the bound
 * command) while the microphone is muted. It has no sound.
 */
export function useTalkWhileMuted(
  showCard: (card: MutedCard) => void,
  enabled = true,
) {
  const show = useRef(showCard);
  show.current = showCard;
  useEffect(() => {
    if (!enabled) return;
    return onDesktopEvent(TALK_WHILE_MUTED_EVENT, () =>
      show.current({
        notification_id: mutedCardId,
        microphone_muted: true,
        arrived_at: Date.now(),
        needs_answer: false,
        section: "needs_attention",
      }),
    );
  }, [enabled]);
}
