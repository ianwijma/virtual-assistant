// How the page of the cards talks to its window, and how the main window tells
// it what the person sees. The desktop's side is `src-tauri/src/card_window`.

import type { NotificationDelivered } from "@heem/bridge";
import { useEffect, useState } from "react";
import type { CardDetail } from "./cardDetail";

/** What decides beside the cards themselves whether they show. */
export type CardSurroundings = {
  /** The computer is locked: no card shows, and none times out. */
  locked: boolean;
  /** The person has the Timers area in front of them. */
  timers_in_sight: boolean;
  /** How much a card shows: less while the screen is shared. */
  detail: CardDetail;
};

const SURROUNDINGS_EVENT = "card-surroundings";

const inTauri = "__TAURI_INTERNALS__" in globalThis;

/**
 * Whether the cards have a window of their own, as the desktop said when it
 * made this page. Then the main window draws none.
 */
export const cardsApart = "__HEEM_CARDS_APART__" in globalThis;

function invokeCommand(name: string, args?: Record<string, unknown>) {
  if (!inTauri) return;
  import("@tauri-apps/api/core")
    .then(({ invoke }) => invoke(name, args))
    .catch((error) => console.warn(`cards: ${name} failed`, error));
}

/** Show the window this high, with the room around the cards. */
export function showCardWindow(height: number) {
  invokeCommand("cards_show", { height });
}

/** Hide the window: no card is left. */
export function hideCardWindow() {
  invokeCommand("cards_hide");
}

/** The sound of a delivery shown for the first time. */
export function playNotificationSound(
  arrival: NotificationDelivered["arrival"],
) {
  invokeCommand("notification_sound", { arrival });
}

/** The sound of a clipboard item another device sent here. */
export function playSentItemSound() {
  invokeCommand("clipboard_arrival_sound");
}

/** What the desktop says of the lock and of the main window. */
export function useCardSurroundings(): CardSurroundings {
  const [surroundings, setSurroundings] = useState<CardSurroundings>({
    locked: false,
    timers_in_sight: false,
    // No card until the desktop says it: the person may have chosen that none
    // shows.
    detail: inTauri ? "nothing" : "everything",
  });
  useEffect(() => {
    if (!inTauri) return;
    let stopped = false;
    let stop: (() => void) | undefined;
    // Listen first, then read: a change in between is not missed.
    let heard = false;
    Promise.all([
      import("@tauri-apps/api/event"),
      import("@tauri-apps/api/core"),
    ])
      .then(async ([{ listen }, { invoke }]) => {
        stop = await listen<CardSurroundings>(SURROUNDINGS_EVENT, (event) => {
          heard = true;
          setSurroundings(event.payload);
        });
        if (stopped) {
          stop();
          return;
        }
        const now = await invoke<CardSurroundings>("card_surroundings");
        if (!stopped && !heard) setSurroundings(now);
      })
      .catch((error) => {
        console.warn("cards: no surroundings", error);
        // It never says it: better a card without its text than none.
        if (!stopped && !heard)
          setSurroundings((now) => ({ ...now, detail: "who" }));
      });
    return () => {
      stopped = true;
      stop?.();
    };
  }, []);
  return surroundings;
}

/**
 * The window with the areas (the launcher, or the main window where that has
 * them) tells the desktop whether the person has its Timers area in front of
 * them: it is open, and the window has the focus. Returns the same.
 */
export function useTimersInSight(timersOpen: boolean): boolean {
  const [focused, setFocused] = useState(() => document.hasFocus());
  useEffect(() => {
    const on = () => setFocused(true);
    const off = () => setFocused(false);
    window.addEventListener("focus", on);
    window.addEventListener("blur", off);
    return () => {
      window.removeEventListener("focus", on);
      window.removeEventListener("blur", off);
    };
  }, []);
  const inSight = timersOpen && focused;
  useEffect(() => {
    if (cardsApart) invokeCommand("timers_in_sight", { inSight });
  }, [inSight]);
  return inSight;
}
