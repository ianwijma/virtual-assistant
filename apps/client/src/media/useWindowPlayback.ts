import type { Bridge, ComposedCard } from "@heem/bridge";
import { musicOf, usePlayback } from "@heem/screens";
import { useCallback, useEffect } from "react";
import { mainWindowIsOpen } from "../assistantWindow/assistantWindow";
import { onDesktopEvent } from "../settings/desktopEvent";
import { mediaRelay } from "./mediaRelay";

const inTauri = "__TAURI_INTERNALS__" in window;

/** The windows that show cards. Each has a playback of its own. */
export type PlayingWindow = "main" | "assistant";

/** A window tells the others that a player starts in it. */
const STARTS_EVENT = "window-starts-to-play";
type Starts = { startingWindow: PlayingWindow; playerId: string };

/**
 * The playback of this window. One window sounds at a time: what starts here
 * stops the other. A card plays by itself once, in one window. Its music does
 * so when it arrives: in the main window, where its row and its Chat are, and
 * in the assistant's window while the main one is closed.
 */
export function useWindowPlayback(bridge: Bridge, own: PlayingWindow) {
  const { playback, onCard, stop, passOver } = usePlayback(
    bridge,
    mediaRelay,
    (playerId) => {
      if (!inTauri) return;
      const starts: Starts = { startingWindow: own, playerId };
      import("@tauri-apps/api/event")
        .then(({ emit }) => emit(STARTS_EVENT, starts))
        .catch((error) =>
          console.warn("could not tell the other window of the music", error),
        );
    },
  );
  useEffect(() => {
    if (!inTauri) return;
    return onDesktopEvent<Starts>(
      STARTS_EVENT,
      ({ startingWindow, playerId }) => {
        if (startingWindow === own) return;
        passOver(playerId);
        stop();
      },
    );
  }, [own, passOver, stop]);
  const onCardHere = useCallback(
    (composed: ComposedCard) => {
      if (own === "main" || !inTauri) {
        onCard(composed);
        return;
      }
      const players = musicOf(composed);
      // At once: its card may be drawn here before the answer comes.
      for (const { playerId } of players) passOver(playerId);
      mainWindowIsOpen().then(
        (open) => {
          if (!open) for (const player of players) playback.play(player);
        },
        (error) =>
          console.warn("could not see whether the main window is open", error),
      );
    },
    [own, onCard, passOver, playback],
  );
  return { playback, onCard: onCardHere };
}
