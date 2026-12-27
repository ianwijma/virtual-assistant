import type { Bridge, ComposedCard } from "@heem/bridge";
import { type A2uiMessage, type MediaPlayback, mediaPlayersOf } from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { createPlayback, type MediaRelay } from "./playback";

/**
 * The one playback of the app. Use it once, above the screens, so that music
 * goes on whatever screen is open. It stops when the app closes.
 */
export function usePlayback(
  bridge: Bridge,
  relay: MediaRelay,
  /** Something starts to play here, for an app with more than one window. */
  onStart?: () => void,
): {
  playback: MediaPlayback;
  /** Starts the music of a card that arrives, also while Chat is closed. */
  onCard: (composed: ComposedCard) => void;
  /** What plays here stops, and keeps its place. */
  stop: () => void;
} {
  const onStartRef = useRef(onStart);
  onStartRef.current = onStart;
  const [playback] = useState(() =>
    createPlayback({ bridge, relay, onStart: () => onStartRef.current?.() }),
  );
  useEffect(() => () => playback.stop(), [playback]);
  const onCard = useCallback(
    (composed: ComposedCard) => {
      for (const player of mediaPlayersOf(
        composed.a2ui_messages as A2uiMessage[],
      )) {
        // A video has to be seen: it starts once its card is on the screen.
        if (player.items[0]?.media_kind === "audio") playback.appear(player);
      }
    },
    [playback],
  );
  return { playback, onCard, stop: playback.stop };
}
