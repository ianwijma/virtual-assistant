import type { Bridge } from "@heem/bridge";
import { NotificationStack } from "@heem/ui";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useShownAccent } from "../accent/useShownAccent";
import { openBridge } from "../bridge";
import { wireDevice } from "../launcher/deviceWiring";
import { createNotificationHub } from "../notificationHub";
import {
  hideCardWindow,
  playNotificationSound,
  playSentItemSound,
  showCardWindow,
} from "../tauriPlatform/cards";
import { CARD_STAY_MS } from "./cardShelf";
import { useCardSurroundings } from "./cardSurroundings";
import type { NotificationFeed } from "./feed";
import { cardEntry } from "./NotificationCards";
import { useRingingTimers } from "./ringingTimers";
import { useNotificationCards } from "./useNotificationCards";
import { useSentItems } from "./useSentItems";
import { useSignInEnded } from "./useSignInEnded";
import { useTalkWhileMuted } from "./useTalkWhileMuted";

const inTauri = "__TAURI_INTERNALS__" in window;

/**
 * The room above (`pt-4`) and below (`pb-8`, for the shadow) the cards: `ROOM`
 * and `ROOM_BELOW` in card_window.
 */
const room = 16 + 32;
/** The cards fold with `--t-slow` (420 ms): the window gets lower after it. */
const foldMs = 450;

type Wiring = {
  bridge: Bridge;
  feed: NotificationFeed;
  deviceOwner: Promise<{ type: "device"; device: string }>;
};

// The page has a bridge of its own, as the launcher has.
function wire(): Wiring {
  const hub = createNotificationHub(openBridge(), {
    appSendsReceipts: inTauri,
  });
  const { deviceOwner } = wireDevice(hub.bridge, inTauri);
  return { bridge: hub.bridge, feed: hub.feed, deviceOwner };
}

/** The height the stack wants, also where the window is still too low for it. */
function wantedHeight(stack: HTMLElement): number {
  const bound = stack.style.maxHeight;
  stack.style.maxHeight = "none";
  const { offsetHeight } = stack;
  stack.style.maxHeight = bound;
  return offsetHeight;
}

/**
 * The page of the window of the cards. The window is as high as the cards
 * need, never takes the keyboard, and is hidden while there is no card, while the
 * computer is locked, and while the screen is shared when the person chose so.
 */
export function CardsRoot() {
  const [{ bridge, feed, deviceOwner }] = useState(wire);
  useShownAccent(bridge, deviceOwner, false);
  const { locked, timers_in_sight, detail } = useCardSurroundings();
  // No card shows now. They wait.
  const waiting = locked || detail === "nothing";
  const {
    cards,
    showCard,
    dismiss,
    listOpen,
    setListOpen,
    holdCards,
    clearCards,
  } = useNotificationCards(feed, playNotificationSound);
  useSignInEnded(bridge, clearCards);
  useSentItems(bridge, showCard, playSentItemSound);
  useTalkWhileMuted(showCard, dismiss, inTauri);
  const ringing = useRingingTimers(bridge, true, detail);

  // While they wait no card times out: each gets its full time after it.
  useEffect(() => holdCards(waiting), [waiting, holdCards]);

  useEffect(() => {
    // The window shows only the cards: nothing of the page paints behind them.
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  }, []);

  const now = Date.now();
  const entries = waiting
    ? []
    : [
        ...(timers_in_sight ? [] : ringing),
        ...cards.map((card) => cardEntry(card, now, detail)),
      ];

  const frame = useRef<HTMLDivElement>(null);
  /** The height the window has now, or 0 while it is hidden. */
  const height = useRef(0);
  const count = entries.length;
  // The stack is as high as its count of cards and its open list make it.
  useLayoutEffect(() => {
    const stack = frame.current?.firstElementChild;
    if (count === 0 || !(stack instanceof HTMLElement)) {
      height.current = 0;
      hideCardWindow();
      return;
    }
    const resize = () => {
      height.current = wantedHeight(stack) + room;
      showCardWindow(height.current);
    };
    // Higher at once. Lower only when the cards have folded.
    if (wantedHeight(stack) + room >= height.current) {
      resize();
      return;
    }
    const folded = setTimeout(resize, foldMs);
    return () => clearTimeout(folded);
  }, [count, listOpen]);

  // A touch outside the window never reaches this page, so an open list closes
  // by itself some time after the pointer left it.
  const leaving = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(leaving.current), []);

  return (
    <div
      ref={frame}
      className="box-border h-screen w-screen overflow-hidden px-4 pt-4 pb-8 text-text"
      onPointerEnter={() => clearTimeout(leaving.current)}
      onPointerLeave={() => {
        clearTimeout(leaving.current);
        leaving.current = setTimeout(() => setListOpen(false), CARD_STAY_MS);
      }}
    >
      <NotificationStack
        // There is nothing behind the cards that this page could blur.
        fallback="solid"
        open={listOpen}
        onOpenChange={setListOpen}
        notifications={entries}
      />
    </div>
  );
}
