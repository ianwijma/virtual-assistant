import type { Bridge, ComposedCard } from "@heem/bridge";
import { usePlayback } from "@heem/screens";
import { useCallback, useEffect } from "react";
import { onDesktopEvent } from "../settings/desktopEvent";
import { mediaRelay } from "./mediaRelay";

const inTauri = "__TAURI_INTERNALS__" in window;

/** The windows that show cards. Each has a playback of its own. */
export type PlayingWindow = "main" | "assistant";

/** A window tells the others that it starts to play, with its own name. */
const STARTS_EVENT = "window-starts-to-play";

/**
 * The playback of this window. One window sounds at a time: what starts here
 * stops the other. The music of a card that arrives starts by itself in the
 * main window, where its row and its Chat are, and in the assistant's window
 * while the main one is closed.
 */
export function useWindowPlayback(bridge: Bridge, own: PlayingWindow) {
  const { playback, onCard, stop } = usePlayback(bridge, mediaRelay, () => {
    if (!inTauri) return;
    import("@tauri-apps/api/event")
      .then(({ emit }) => emit(STARTS_EVENT, own))
      .catch((error) =>
        console.warn("could not tell the other window of the music", error),
      );
  });
  useEffect(() => {
    if (!inTauri) return;
    return onDesktopEvent<PlayingWindow>(STARTS_EVENT, (starts) => {
      if (starts !== own) stop();
    });
  }, [own, stop]);
  const onCardHere = useCallback(
    (composed: ComposedCard) => {
      if (own === "main" || !inTauri) {
        onCard(composed);
        return;
      }
      import("@tauri-apps/api/webviewWindow")
        .then(({ WebviewWindow }) => WebviewWindow.getByLabel("main"))
        .then((main) => {
          if (!main) onCard(composed);
        })
        .catch((error) =>
          console.warn("could not see whether the main window is open", error),
        );
    },
    [own, onCard],
  );
  return { playback, onCard: onCardHere };
}
