// The small playing row outside Chat: the media player's own row, on the other
// screens.

import { useSyncExternalStore } from "react";
import { MediaPlayerRow } from "./MediaPlayerParts";
import type { MediaPlayback, MediaPlayerCard } from "./playback";

/**
 * The player the row is for, or nothing: then there is no row. While the
 * player's own card is on the screen the card does it all, so there is no row
 * either. It changes only when the row comes or goes, not with each second.
 */
export function useMusicPlayer(
  playback: MediaPlayback,
): MediaPlayerCard | undefined {
  return useSyncExternalStore(playback.subscribe, () => {
    const player = playback.musicPlayer();
    return player && !playback.isDrawn(player.playerId) ? player : undefined;
  });
}

/** Give it a place of its own, so that it covers nothing. */
export function PlayingRow({
  playback,
  player,
  onOpen,
}: {
  playback: MediaPlayback;
  player: MediaPlayerCard;
  /** A touch on the row: go to the player's card in Chat. */
  onOpen: (playerId: string) => void;
}) {
  const { playerId, items } = player;
  const state = useSyncExternalStore(playback.subscribe, () =>
    playback.stateOf(playerId),
  );
  const item = state && items[state.itemIndex];
  if (!item) return null;
  const nextIndex = state.itemIndex + 1;
  return (
    <section aria-label="Playing" className="flex w-full min-w-[0] flex-col">
      <MediaPlayerRow
        place="outside"
        item={item}
        state={state}
        onNext={
          items.length === 1
            ? undefined
            : items[nextIndex]
              ? () => playback.playItem(player, nextIndex)
              : null
        }
        onPlay={() => playback.play(player)}
        onPause={() => playback.pause(playerId)}
        onOpen={() => onOpen(playerId)}
      />
    </section>
  );
}
