import {
  type FocusEvent,
  type KeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useIsReducedMotion } from "../../../core/shared/hooks";
import { useMotionTokens } from "../../../motion";
import { arrowPlace, movedTo, nearestPlace, type Place } from "./gallery";

/** A finger that rests this long on a picture holds it. */
const holdAfter = 500;
/** A press that goes further than this is a move, in pixels. */
const moveAfter = 6;
/** So close to the edge of what scrolls, a drag scrolls it, in pixels. */
const scrollEdge = 56;
const scrollStep = 14;

/** How the lifted picture stands: slightly turned, and a little larger. */
export const liftedTurn = "4deg";
export const liftedScale = 1.05;

/** The picture that is lifted, and the place it lands on when dropped now. */
export type Lift = {
  key: string;
  from: number;
  to: number;
  by: "pointer" | "keys";
  width: number;
  height: number;
};

type Press = {
  key: string;
  pointerId: number;
  touch: boolean;
  startX: number;
  startY: number;
  x: number;
  y: number;
  /** Where in the picture it was taken. */
  grabX: number;
  grabY: number;
  /** It has the picture: a mouse that moved, or a finger that rested. */
  held: boolean;
  moved: boolean;
  timer: number;
  frame: number;
  listening: AbortController;
};

const isArrow = (key: string) => /^Arrow(Left|Right|Up|Down)$/.test(key);

/** The nearest element around `from` that scrolls up and down, or the page. */
function scrollerOf(from: HTMLElement): Element | null {
  for (let at = from.parentElement; at; at = at.parentElement) {
    if (
      at.scrollHeight > at.clientHeight &&
      /auto|scroll/.test(getComputedStyle(at).overflowY)
    ) {
      return at;
    }
  }
  return document.scrollingElement;
}

/**
 * Moving a picture of the grid to another place: with the mouse, by holding
 * and moving a finger, and with the keyboard. The tiles keep their place in the
 * document until the drop, so the pointer and the focus stay on the picture.
 */
export function usePictureMove({
  anchor,
  shown,
  pictures,
  onReorder,
  onHold,
}: {
  /** The box the tiles are placed in. */
  anchor: RefObject<HTMLElement | null>;
  /** Whether that box is there: an empty gallery has none. */
  shown: boolean;
  pictures: { key: string; name: string }[];
  /** Without it no picture moves. */
  onReorder?: (keys: string[]) => void;
  /** A finger held a picture and let go. */
  onHold?: (key: string, at: { clientX: number; clientY: number }) => void;
}) {
  const [lift, setLiftState] = useState<Lift | null>(null);
  const [spoken, setSpoken] = useState("");
  const { base, ease } = useMotionTokens();
  const reduced = useIsReducedMotion();
  const keys = pictures.map((picture) => picture.key);
  // The listeners on the window outlive a render: the latest are kept here.
  const latest = useRef({ keys, pictures, onReorder, onHold });
  latest.current = { keys, pictures, onReorder, onHold };
  const lifted = useRef<Lift | null>(null);
  const press = useRef<Press | null>(null);
  const tiles = useRef(new Map<string, HTMLElement>());
  const overlay = useRef<HTMLDivElement>(null);
  const movable = onReorder !== undefined;

  const setLift = (next: Lift | null) => {
    lifted.current = next;
    setLiftState(next);
  };
  const timing = {
    duration: base * 1000,
    easing: `cubic-bezier(${ease.join(",")})`,
  };

  /** The places of the grid, first to last, inside the anchor. */
  const places = (): Place[] => {
    const now = lifted.current;
    const order = now
      ? movedTo(latest.current.keys, now.from, now.to)
      : latest.current.keys;
    return order.flatMap((key) => {
      const tile = tiles.current.get(key);
      return tile
        ? {
            left: tile.offsetLeft,
            top: tile.offsetTop,
            width: tile.offsetWidth,
            height: tile.offsetHeight,
          }
        : [];
    });
  };

  /** Puts the lifted picture under the pointer, or on its place for the keys. */
  const placeOverlay = () => {
    const now = lifted.current;
    const box = anchor.current?.getBoundingClientRect();
    if (!now || !box || !overlay.current) return;
    const held = press.current;
    const place = held ? undefined : places()[now.to];
    const left = held ? held.x - held.grabX : box.left + (place?.left ?? 0);
    const top = held ? held.y - held.grabY : box.top + (place?.top ?? 0);
    overlay.current.style.left = `${left}px`;
    overlay.current.style.top = `${top}px`;
  };

  const follow = () => {
    placeOverlay();
    const now = lifted.current;
    const held = press.current;
    const box = anchor.current?.getBoundingClientRect();
    if (!now || !held?.moved || !box) return;
    const to = nearestPlace(places(), held.x - box.left, held.y - box.top);
    if (to !== -1 && to !== now.to) setLift({ ...now, to });
  };

  /** Scrolls while the lifted picture is held near an edge. */
  const scrollAlong = () => {
    const held = press.current;
    if (!held || !anchor.current) return;
    held.frame = requestAnimationFrame(scrollAlong);
    if (!held.moved) return;
    const scroller = scrollerOf(anchor.current);
    if (!scroller) return;
    const box = scroller.getBoundingClientRect();
    const isPage = scroller === document.scrollingElement;
    const top = isPage ? 0 : Math.max(0, box.top);
    const bottom = isPage
      ? window.innerHeight
      : Math.min(window.innerHeight, box.bottom);
    const past =
      held.y < top + scrollEdge
        ? held.y - top - scrollEdge
        : Math.max(0, held.y - bottom + scrollEdge);
    if (past === 0) return;
    const share = Math.max(-1, Math.min(1, past / scrollEdge));
    scroller.scrollTop += Math.round(share * scrollStep);
    follow();
  };

  const release = () => {
    const held = press.current;
    if (!held) return;
    window.clearTimeout(held.timer);
    cancelAnimationFrame(held.frame);
    held.listening.abort();
    press.current = null;
  };

  /** The lifted picture goes from where it is to its tile. */
  const settle = (key: string, to: number) => {
    const tile = tiles.current.get(key);
    const box = anchor.current?.getBoundingClientRect();
    const place = places()[to];
    const from = overlay.current?.getBoundingClientRect();
    if (reduced || !tile || !box || !place || !from) return;
    const x = from.left + from.width / 2 - box.left;
    const y = from.top + from.height / 2 - box.top;
    tile.animate?.(
      [
        {
          translate: `${x - place.left - place.width / 2}px ${y - place.top - place.height / 2}px`,
          rotate: liftedTurn,
          scale: liftedScale,
          zIndex: 2,
        },
        { translate: "0px 0px", rotate: "0deg", scale: 1, zIndex: 2 },
      ],
      timing,
    );
  };

  const pickUp = (key: string, by: Lift["by"]) => {
    const at = latest.current.keys.indexOf(key);
    const tile = tiles.current.get(key);
    if (at === -1 || !tile) return;
    setLift({
      key,
      from: at,
      to: at,
      by,
      width: tile.offsetWidth,
      height: tile.offsetHeight,
    });
  };
  const nameOf = (key: string) =>
    latest.current.pictures.find((picture) => picture.key === key)?.name ?? "";
  const placeWords = (at: number) =>
    `place ${at + 1} of ${latest.current.keys.length}`;

  const drop = () => {
    const now = lifted.current;
    if (!now) return;
    settle(now.key, now.to);
    release();
    setLift(null);
    setSpoken(`${nameOf(now.key)} dropped at ${placeWords(now.to)}.`);
    if (now.from !== now.to) {
      latest.current.onReorder?.(
        movedTo(latest.current.keys, now.from, now.to),
      );
    }
  };
  const cancel = () => {
    const now = lifted.current;
    if (now) {
      settle(now.key, now.from);
      setLift(null);
      setSpoken(
        `Cancelled. ${nameOf(now.key)} is back at ${placeWords(now.from)}.`,
      );
    }
    release();
  };

  // Other pictures, or no moving any more: the lifted picture is let go.
  const signature = keys.join(" ");
  useEffect(
    () => () => {
      release();
      if (lifted.current) setLift(null);
    },
    [signature, movable],
  );

  // A finger that holds a picture does not scroll the page. The listener is
  // there before the touch starts, else the browser does not ask it.
  useEffect(() => {
    const box = anchor.current;
    if (!shown || !movable || !box) return;
    const stay = (event: TouchEvent) => {
      if (press.current?.held && event.cancelable) event.preventDefault();
    };
    box.addEventListener("touchmove", stay, { passive: false });
    return () => box.removeEventListener("touchmove", stay);
  }, [anchor, shown, movable]);

  // The other pictures slide to their new place. Each slide is added to the
  // one that still runs, so a quick drag does not make them jump.
  const before = useRef(new Map<string, { left: number; top: number }>());
  const wasLifted = useRef<string>(undefined);
  useLayoutEffect(() => {
    placeOverlay();
    if (!lift && wasLifted.current === undefined) return;
    const held = lift?.key ?? wasLifted.current;
    for (const [key, tile] of tiles.current) {
      const now = { left: tile.offsetLeft, top: tile.offsetTop };
      const was = before.current.get(key);
      before.current.set(key, now);
      // The first look, when a picture is picked up, only notes the places.
      if (!was || wasLifted.current === undefined || key === held) continue;
      const left = was.left - now.left;
      const top = was.top - now.top;
      if (reduced || (left === 0 && top === 0)) continue;
      tile.animate?.(
        [{ translate: `${left}px ${top}px` }, { translate: "0px 0px" }],
        { ...timing, composite: "add" },
      );
    }
    wasLifted.current = lift?.key;
    if (!lift) before.current.clear();
  }, [lift]);

  const onPointerDown = (
    key: string,
    event: ReactPointerEvent<HTMLElement>,
  ) => {
    const touch = event.pointerType !== "mouse";
    if (press.current || event.button !== 0 || !event.isPrimary) return;
    if (touch ? !movable && !onHold : !movable) return;
    // The remove button on the corner is not a handle.
    if ((event.target as Element).closest("button")) return;
    if (lifted.current) cancel();
    const tile = event.currentTarget;
    const box = tile.getBoundingClientRect();
    const listening = new AbortController();
    const held: Press = {
      key,
      pointerId: event.pointerId,
      touch,
      startX: event.clientX,
      startY: event.clientY,
      x: event.clientX,
      y: event.clientY,
      grabX: event.clientX - box.left,
      grabY: event.clientY - box.top,
      held: false,
      moved: false,
      timer: 0,
      frame: 0,
      listening,
    };
    press.current = held;
    const take = () => {
      held.held = true;
      // The pointer stays with the picture, also outside the window.
      if (!touch) tile.setPointerCapture?.(held.pointerId);
      pickUp(key, "pointer");
      held.frame = requestAnimationFrame(scrollAlong);
    };
    if (touch) {
      held.timer = window.setTimeout(() => {
        if (latest.current.onReorder) {
          take();
          return;
        }
        release();
        latest.current.onHold?.(key, { clientX: held.x, clientY: held.y });
      }, holdAfter);
    }

    const { signal } = listening;
    const mine = (one: PointerEvent) => one.pointerId === held.pointerId;
    window.addEventListener(
      "pointermove",
      (one) => {
        if (!mine(one)) return;
        // The button came up without a word, such as behind a locked screen.
        if (!touch && one.buttons === 0) {
          cancel();
          return;
        }
        held.x = one.clientX;
        held.y = one.clientY;
        const far =
          Math.hypot(held.x - held.startX, held.y - held.startY) > moveAfter;
        if (far && !held.held) {
          // A finger that moves at once scrolls the page.
          if (touch) release();
          else take();
        }
        if (far && held.held) held.moved = true;
        if (held.moved) follow();
      },
      { signal },
    );
    window.addEventListener(
      "pointerup",
      (one) => {
        if (!mine(one)) return;
        if (held.moved) drop();
        else {
          const wasHeld = held.held;
          release();
          setLift(null);
          if (wasHeld) {
            latest.current.onHold?.(key, { clientX: held.x, clientY: held.y });
          }
        }
      },
      { signal },
    );
    window.addEventListener(
      "pointercancel",
      (one) => {
        if (mine(one)) cancel();
      },
      { signal },
    );
    window.addEventListener("blur", cancel, { signal });
    window.addEventListener("scroll", follow, { signal, capture: true });
    window.addEventListener(
      "keydown",
      (one) => {
        if (one.key !== "Escape" || !held.held) return;
        one.preventDefault();
        one.stopPropagation();
        cancel();
      },
      { signal, capture: true },
    );
  };

  const onKeyDown = (key: string, event: KeyboardEvent<HTMLElement>) => {
    if (!movable || event.target !== event.currentTarget) return;
    const now = lifted.current;
    if (!now) {
      if (event.key !== " " || press.current) return;
      event.preventDefault();
      if (event.repeat) return;
      pickUp(key, "keys");
      const at = latest.current.keys.indexOf(key);
      setSpoken(
        `${nameOf(key)} picked up, at ${placeWords(at)}. The arrows move it, Space drops it, Escape cancels.`,
      );
      return;
    }
    // Tab goes on, and leaving the picture cancels.
    if (now.by !== "keys" || event.key === "Tab") return;
    // The shortcuts of the browser and of the system go on.
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    if (event.key === " ") {
      if (!event.repeat) drop();
    } else if (event.key === "Escape") {
      event.stopPropagation();
      cancel();
    } else if (isArrow(event.key)) {
      const to = arrowPlace(event.key, now.to, places());
      if (to === now.to) return;
      setLift({ ...now, to });
      setSpoken(`Place ${to + 1} of ${latest.current.keys.length}.`);
    }
  };

  // For the keys: the place it lands on stays in view, and the lifted picture
  // stays on it when the page scrolls.
  const byKeys = lift?.by === "keys";
  useEffect(() => {
    if (!byKeys || !lift) return;
    tiles.current.get(lift.key)?.scrollIntoView?.({ block: "nearest" });
    placeOverlay();
    const listening = new AbortController();
    const { signal } = listening;
    window.addEventListener("scroll", placeOverlay, { signal, capture: true });
    window.addEventListener("resize", placeOverlay, { signal });
    return () => listening.abort();
  }, [byKeys, lift]);

  const order = lift ? movedTo(keys, lift.from, lift.to) : keys;
  return {
    lift,
    spoken,
    overlay,
    reduced,
    /** What the tile of a picture gets. */
    tileProps: (key: string) => ({
      ref: (tile: HTMLDivElement | null) => {
        if (tile) tiles.current.set(key, tile);
        else tiles.current.delete(key);
      },
      style: lift ? { order: order.indexOf(key) } : undefined,
      onPointerDown: (event: ReactPointerEvent<HTMLDivElement>) =>
        onPointerDown(key, event),
      onKeyDown: (event: KeyboardEvent<HTMLDivElement>) =>
        onKeyDown(key, event),
      onBlur: (_event: FocusEvent<HTMLDivElement>) => {
        if (lifted.current?.by === "keys" && lifted.current.key === key) {
          cancel();
        }
      },
    }),
  };
}
