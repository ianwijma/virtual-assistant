// How the page of the cards talks to its window, and how the main window tells
// it what the person sees. The desktop's side is `src-tauri/src/card_window`.

import type { NotificationDelivered } from "@heem/bridge";
import type { CardSurroundings } from "../notifications/cardSurroundings";
import type { DeviceCards } from "../platform/platform";
import { onDesktopEvent } from "./desktopEvent";

const SURROUNDINGS_EVENT = "card-surroundings";
/** The event of `TALK_WHILE_MUTED_EVENT` of the desktop. */
const TALK_WHILE_MUTED_EVENT = "heem-listening:talk-while-muted";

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
function watchSurroundings(
  listener: (surroundings: CardSurroundings) => void,
  onFailed: () => void,
): () => void {
  let stopped = false;
  let stop: (() => void) | undefined;
  // Listen first, then read: a change in between is not missed.
  let heard = false;
  Promise.all([import("@tauri-apps/api/event"), import("@tauri-apps/api/core")])
    .then(async ([{ listen }, { invoke }]) => {
      stop = await listen<CardSurroundings>(SURROUNDINGS_EVENT, (event) => {
        heard = true;
        listener(event.payload);
      });
      if (stopped) {
        stop();
        return;
      }
      const now = await invoke<CardSurroundings>("card_surroundings");
      if (!stopped && !heard) listener(now);
    })
    .catch((error) => {
      console.warn("cards: no surroundings", error);
      if (!stopped && !heard) onFailed();
    });
  return () => {
    stopped = true;
    stop?.();
  };
}

/** What a click on the card of a timer does, by this device's setting. */
async function openTimersByClick(): Promise<boolean> {
  const { invoke } = await import("@tauri-apps/api/core");
  const choice = await invoke<string>("timer_card_click").catch(() => "stop");
  if (choice !== "open_timers") return false;
  await invoke("launcher_hand_over", {
    command: { command: "open_area", area_key: "timers" },
  });
  return true;
}

export const tauriCards: DeviceCards = {
  apart: cardsApart,
  playNotificationSound,
  playSentItemSound,
  watchSurroundings,
  tellTimersInSight: (inSight) => invokeCommand("timers_in_sight", { inSight }),
  openTimersByClick,
  onTalkWhileMuted: (listener) =>
    onDesktopEvent(TALK_WHILE_MUTED_EVENT, listener),
};
