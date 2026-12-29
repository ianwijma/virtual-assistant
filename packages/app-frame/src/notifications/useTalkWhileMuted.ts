import { useEffect, useRef } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import type { MutedCard } from "./cardShelf";

/** One id: a second try to talk replaces the card, it adds none. */
const mutedCardId = "microphone-muted";

/**
 * Shows a card when a person wants to talk (the push-to-talk key, or the bound
 * command) while the microphone is muted, and takes it away when the mute ends.
 * It has no sound.
 */
export function useTalkWhileMuted(
  showCard: (card: MutedCard) => void,
  dismiss: (id: string) => void,
  enabled = true,
) {
  const { cards, listening } = usePlatform();
  const now = useRef({ showCard, dismiss });
  now.current = { showCard, dismiss };
  useEffect(() => {
    if (!enabled || !cards || !listening) return;
    // Not known until the first change: the desktop tells of the talk only
    // while muted.
    let muted: boolean | undefined;
    const stops = [
      listening.onStatus((status) => {
        muted = status.muted;
        if (!muted) now.current.dismiss(mutedCardId);
      }),
      cards.onTalkWhileMuted(() => {
        // The mute ended just before this came.
        if (muted === false) return;
        now.current.showCard({
          notification_id: mutedCardId,
          microphone_muted: true,
          arrived_at: Date.now(),
          needs_answer: false,
          section: "needs_attention",
        });
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [enabled, cards, listening]);
}
