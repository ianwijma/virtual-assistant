import { useEffect, useRef } from "react";
import { onDesktopEvent } from "../settings/desktopEvent";
import { LISTENING_STATUS_EVENT } from "../settings/listening";
import type { MutedCard } from "./cardShelf";

/** The event of `TALK_WHILE_MUTED_EVENT` of the desktop. */
const TALK_WHILE_MUTED_EVENT = "heem-listening:talk-while-muted";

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
  const now = useRef({ showCard, dismiss });
  now.current = { showCard, dismiss };
  useEffect(() => {
    if (!enabled) return;
    // Not known until the first change: the desktop tells of the talk only
    // while muted.
    let muted: boolean | undefined;
    const stops = [
      onDesktopEvent<{ muted: boolean }>(LISTENING_STATUS_EVENT, (status) => {
        muted = status.muted;
        if (!muted) now.current.dismiss(mutedCardId);
      }),
      onDesktopEvent(TALK_WHILE_MUTED_EVENT, () => {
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
  }, [enabled]);
}
