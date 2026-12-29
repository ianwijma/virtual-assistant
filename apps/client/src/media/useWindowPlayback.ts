import type { Bridge, ComposedCard } from "@heem/bridge";
import { musicOf, usePlayback } from "@heem/screens";
import { useCallback, useEffect } from "react";
import { mainWindowIsOpen } from "../assistantWindow/assistantWindow";
import { onWindowMessage, tellWindows } from "../windowMessages";
import { mediaRelay } from "./mediaRelay";

const inTauri = "__TAURI_INTERNALS__" in window;

/** The windows that show cards. Each has a playback of its own. */
export type PlayingWindow = "main" | "assistant" | "launcher" | "settings";

/**
 * The playback of this window. One window sounds at a time: what starts here
 * stops the other. A card plays by itself once, in one window. Its music does
 * so when it arrives: in the main window, where its row and its Chat are, and
 * in the assistant's window while the main one is closed or has no areas. In
 * the launcher and the settings nothing plays by itself.
 */
export function useWindowPlayback(bridge: Bridge, own: PlayingWindow) {
  const { playback, onCard, stop, passOver } = usePlayback(
    bridge,
    mediaRelay,
    (playerId) => tellWindows({ kind: "player_starts", playerId }),
  );
  useEffect(
    () =>
      onWindowMessage("player_starts", ({ playerId }) => {
        passOver(playerId);
        stop();
      }),
    [passOver, stop],
  );
  const onCardHere = useCallback(
    (composed: ComposedCard) => {
      if (own === "main" || !inTauri) {
        onCard(composed);
        return;
      }
      const players = musicOf(composed);
      // At once: its card may be drawn here before the answer comes.
      for (const { playerId } of players) passOver(playerId);
      if (own !== "assistant") return;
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
