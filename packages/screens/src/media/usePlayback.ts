import type { Bridge, ComposedCard } from "@heem/bridge";
import {
  type A2uiMessage,
  type MediaPlayback,
  type MediaPlayerCard,
  mediaPlayersOf,
} from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { createPlayback, type MediaRelay } from "./playback";

/** The players of a card that start by themselves when it arrives: its music. */
export function musicOf(composed: ComposedCard): MediaPlayerCard[] {
  return mediaPlayersOf(composed.a2ui_messages as A2uiMessage[]).filter(
    // A video has to be seen: it starts once its card is on the screen.
    (player) => player.items[0]?.media_kind === "audio",
  );
}

/**
 * The one playback of the app. Use it once, above the screens, so that music
 * goes on whatever screen is open. It stops when the app closes.
 */
export function usePlayback(
  bridge: Bridge,
  relay: MediaRelay,
  /** A player starts here, for an app with more than one window. */
  onStart?: (playerId: string) => void,
): {
  playback: MediaPlayback;
  /** Starts the music of a card that arrives, also while Chat is closed. */
  onCard: (composed: ComposedCard) => void;
  /** What plays here stops, and keeps its place. */
  stop: () => void;
  /** This player does not start by itself here: another window has it. */
  passOver: (playerId: string) => void;
} {
  const onStartRef = useRef(onStart);
  onStartRef.current = onStart;
  const [playback] = useState(() =>
    createPlayback({
      bridge,
      relay,
      onStart: (playerId) => onStartRef.current?.(playerId),
    }),
  );
  useEffect(() => () => playback.stop(), [playback]);
  const onCard = useCallback(
    (composed: ComposedCard) => {
      for (const player of musicOf(composed)) playback.appear(player);
    },
    [playback],
  );
  return {
    playback,
    onCard,
    stop: playback.stop,
    passOver: playback.passOver,
  };
}
