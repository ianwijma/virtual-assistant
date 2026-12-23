import { X } from "@heem/assets/icons";
import {
  createContext,
  type ReactNode,
  type TouchEvent,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useMotionTokens } from "../../../motion";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Glass, Scrim } from "../../../core/surface/Surface";
import { type FocusLayer, removeFocusLayer } from "./layer-stack";
import {
  type SheetLook,
  sheetAwayTransform,
  sheetFrames,
  sheetPhase,
} from "./sheet-motion";

// What the layer tells the sheet in it. `shared`: controls outside the sheet
// (marked `data-sheet-interactive`) are part of the task, so the sheet is not
// the only thing a screen reader may reach.
const SheetScope = createContext({ shared: false });

/** The widest a sheet gets: a card 384, a form 448, the leave sheet 320. */
export type SheetKind = "card" | "form" | "leave";

export type SheetProps = {
  kind?: SheetKind;
  /** Rises from the bottom, full width, with a grab handle and an X. */
  lower?: boolean;
  title?: ReactNode;
  /** The name a screen reader says for the dialog. Without it the title names it. */
  label?: string;
  /** Shows the X (32 roomy, 24 compact, 8 from the corner) when given. */
  onClose?: () => void;
  closeLabel?: string;
  /** The button row at the foot. */
  actions?: ReactNode;
  className?: string;
  children?: ReactNode;
};

// The widest a sheet gets, in steps of s-16.
const widths: Record<SheetKind, string> = {
  card: "max-w-[calc(var(--s-16)*6)]",
  form: "max-w-[calc(var(--s-16)*7)]",
  leave: "max-w-[calc(var(--s-16)*5)]",
};

// Where blur is not possible a sheet is solid: rows under flat glass would show through.
const solidWithoutBlur =
  "supports-[not(backdrop-filter:blur(1px))]:bg-glass-solid!";

const fade =
  "[mask-image:linear-gradient(to_bottom,#000_calc(100%-var(--control-h)*.6),transparent)]";

// The content of a sheet. When it is longer than the room, it scrolls inside
// with a faint fade at the cut-off, gone at the end; the title and the X stay.
function Content({ children }: { children?: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [overflowing, setOverflowing] = useState(false);
  const [atEnd, setAtEnd] = useState(true);
  const measure = () => {
    const element = box.current;
    if (!element) return;
    setOverflowing(element.scrollHeight > element.clientHeight + 1);
    setAtEnd(
      element.scrollTop + element.clientHeight >= element.scrollHeight - 1,
    );
  };
  // It measures again when the window or the content changes size, not only on a scroll.
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    for (const child of Array.from(element.children)) observer.observe(child);
    return () => observer.disconnect();
  }, [children]);
  return (
    <div
      ref={box}
      onScroll={measure}
      data-sheet-scroll=""
      className={cx(
        "flex min-h-[0] flex-col gap-[var(--sheet-gap)]",
        overflowing &&
          "overflow-y-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
        overflowing && !atEnd && fade,
      )}
    >
      {children}
    </div>
  );
}

/** Thick glass over the rest of the screen, in the middle or from the bottom. */
export function Sheet({
  kind = "card",
  lower,
  title,
  label,
  onClose,
  closeLabel = "Close",
  actions,
  className,
  children,
}: SheetProps) {
  const leave = kind === "leave";
  const titleId = useId();
  const { shared } = useContext(SheetScope);
  return (
    <Glass
      thick
      role="dialog"
      aria-modal={shared ? "false" : "true"}
      aria-label={label}
      aria-labelledby={!label && title ? titleId : undefined}
      tabIndex={-1}
      className={cx(
        "relative flex w-full flex-col p-4 outline-none",
        solidWithoutBlur,
        kind === "form" || leave
          ? "gap-[var(--sheet-gap)] [--sheet-gap:var(--s-4)]"
          : "gap-[var(--sheet-gap)] [--sheet-gap:var(--s-3)]",
        lower
          ? "max-h-[85%] rounded-b-none border-b-0 pb-6"
          : cx("max-h-full", widths[kind]),
        className,
      )}
    >
      {lower ? (
        <span
          aria-hidden="true"
          className="-mt-1 h-1 w-8 flex-none self-center rounded-full bg-text-3"
        />
      ) : null}
      {onClose ? (
        <Button
          kind="quiet"
          size="small"
          iconOnly
          aria-label={closeLabel}
          onClick={onClose}
          className="absolute! top-2 right-2 z-[1]"
        >
          <Icon icon={X} small />
        </Button>
      ) : null}
      {title ? (
        <div
          id={titleId}
          className={cx(
            "flex min-w-[0] flex-none items-center gap-2 [&>svg]:text-text-2",
            onClose && "pr-[calc(var(--control-h-sm)+var(--s-2))]",
            kind === "form" ? "type-heading" : "type-body-strong",
          )}
        >
          {title}
        </div>
      ) : null}
      {children ? <Content>{children}</Content> : null}
      {actions ? (
        <div className="flex flex-none gap-2 [&>*]:min-w-[0] [&>*]:flex-1">
          {actions}
        </div>
      ) : null}
    </Glass>
  );
}

// The layers that are open, the newest last. Only the newest answers Esc and Tab.
const openLayers: FocusLayer<Element>[] = [];

// Whether a motion that was started on `target` still sets its look.
function movedBy(animation: Animation | undefined, target: Element) {
  if (!animation || animation.playState === "idle") return false;
  return (
    animation.effect instanceof KeyframeEffect &&
    animation.effect.target === target
  );
}

// The sheet's transform and opacity as they are on screen now.
function lookOf(element: Element): SheetLook {
  const style = getComputedStyle(element);
  return { transform: style.transform, opacity: Number(style.opacity) };
}

const focusable =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

// How far down a touch must travel, and how little sideways, to count as a swipe down.
const swipeDistance = 56;

/**
 * Fills its positioned parent: the dimmed layer (the page colour at 55%, a
 * slight blur) and the sheet, in the middle or, when lower, flush at the
 * bottom. A touch on the dimmed area, Esc and a swipe down call `onDismiss`.
 * Focus goes into the sheet, stays in it (and in whatever is marked
 * `data-sheet-interactive` in the parent, such as the numbered slots of the
 * tab bar) and returns to where it was when the layer goes. A sheet opens
 * growing out of `origin`, the card or button that was touched, when given.
 *
 * The layer owns its presence. While `open` is false it stays until the
 * closing motion has ended (the sheet shrinks back into `origin`, or with
 * reduced motion only fades), then it unmounts itself. A `still` layer is
 * only drawn: no motion, no focus, no Esc, for examples that stay open.
 */
export function SheetLayer({
  open = true,
  still,
  onDismiss,
  lower,
  origin,
  className,
  children,
}: {
  open?: boolean;
  still?: boolean;
  onDismiss?: () => void;
  lower?: boolean;
  origin?: HTMLElement | null;
  className?: string;
  children: ReactNode;
}) {
  const layer = useRef<HTMLDivElement>(null);
  const dismiss = useRef(onDismiss);
  dismiss.current = onDismiss;
  const tokens = useMotionTokens();
  const reduced = tokens.fast === 0;
  const motion = useRef({ reduced, tokens, origin, lower });
  motion.current = { reduced, tokens, origin, lower };

  // Whether the closing motion has ended; a layer that is open again is not finished.
  const [finished, setFinished] = useState(!open);
  if (open && finished) setFinished(false);
  const phase = sheetPhase(open, finished);
  const active = phase === "open" && !still;
  const closing = phase === "closing";
  const [shared, setShared] = useState(false);

  // The motion now on the dimmed layer and on the sheet, if any.
  const running = useRef<{ dim?: Animation; dialog?: Animation }>({});

  // The sheet appears (grown out of what was touched, risen from below, or
  // only faded with reduced motion) and goes the same way back; then the layer
  // is finished and takes itself away. A motion is not stopped when its phase
  // ends: the next one reads the look on screen first, stops it and starts
  // from there, so opening again half way through closing does not jump.
  useLayoutEffect(() => {
    const before = running.current;
    running.current = {};
    if (phase === "gone") return;
    const opening = phase === "open";
    const element = layer.current;
    const dialog = element?.querySelector<HTMLElement>('[role="dialog"]');
    const dim = element?.firstElementChild;
    if (
      still ||
      !dialog ||
      !(dim instanceof HTMLElement) ||
      typeof dialog.animate !== "function"
    ) {
      before.dim?.cancel();
      before.dialog?.cancel();
      if (!opening) setFinished(true);
      return;
    }
    const shown = movedBy(before.dialog, dialog) ? lookOf(dialog) : undefined;
    const shownDim = movedBy(before.dim, dim)
      ? Number(getComputedStyle(dim).opacity)
      : undefined;
    before.dim?.cancel();
    before.dialog?.cancel();
    const now = motion.current;
    const origin = now.origin?.isConnected
      ? now.origin.getBoundingClientRect()
      : undefined;
    const away = {
      transform: sheetAwayTransform({
        lower: now.lower,
        origin,
        end: dialog.getBoundingClientRect(),
      }),
      opacity: origin ? 1 : 0,
    };
    const fill = opening ? "none" : "forwards";
    const fadeTiming = {
      duration: now.tokens.base * 1000,
      easing: "linear",
      fill,
    } as const;
    const dimMotion = dim.animate(
      [
        { opacity: shownDim ?? (opening ? 0 : 1) },
        { opacity: opening ? 1 : 0 },
      ],
      fadeTiming,
    );
    const dialogMotion = dialog.animate(
      sheetFrames({ opening, reduced: now.reduced, away, shown }),
      now.reduced
        ? fadeTiming
        : {
            duration: now.tokens.slow * 1000,
            easing: `cubic-bezier(${(opening ? now.tokens.spring : now.tokens.ease).join(",")})`,
            fill,
          },
    );
    running.current = { dim: dimMotion, dialog: dialogMotion };
    if (!opening) {
      dialogMotion.onfinish = () => {
        if (running.current.dialog === dialogMotion) setFinished(true);
      };
    }
  }, [phase, still]);

  // Controls outside the sheet that belong to its task (the numbered slots of
  // the tab bar while editing): the sheet then does not claim to be the only
  // thing a screen reader may reach, and the rest of the screen is hidden from
  // it instead.
  useLayoutEffect(() => {
    const element = layer.current;
    const scope = element?.parentElement;
    if (!active || !element || !scope) return;
    const outside = Array.from(
      scope.querySelectorAll<HTMLElement>("[data-sheet-interactive]"),
    ).filter((found) => !element.contains(found));
    setShared(outside.length > 0);
    if (outside.length === 0) return;
    const hidden: Element[] = [];
    for (const sibling of Array.from(scope.children)) {
      if (sibling === element) continue;
      if (outside.some((found) => sibling.contains(found))) continue;
      if (sibling.hasAttribute("aria-hidden")) continue;
      sibling.setAttribute("aria-hidden", "true");
      hidden.push(sibling);
    }
    return () => {
      for (const sibling of hidden) sibling.removeAttribute("aria-hidden");
    };
  });

  // Esc and Tab belong to the newest layer only; focus goes in and comes back.
  useEffect(() => {
    const element = layer.current;
    if (!active || !element) return;
    // Focus goes back to what was touched when it can take focus: a click
    // does not focus a button in every browser.
    const origin = motion.current.origin;
    const self: FocusLayer<Element> = {
      opener:
        origin?.isConnected && origin.matches(focusable)
          ? origin
          : document.activeElement,
    };
    openLayers.push(self);
    const dialog = element.querySelector<HTMLElement>('[role="dialog"]');
    const inScope = () => {
      const scope = element.parentElement ?? element;
      return Array.from(scope.querySelectorAll<HTMLElement>(focusable)).filter(
        (found) =>
          element.contains(found) ||
          found.closest("[data-sheet-interactive]") !== null,
      );
    };
    if (dialog && !dialog.contains(document.activeElement)) {
      const first = Array.from(
        dialog.querySelectorAll<HTMLElement>(focusable),
      )[0];
      (first ?? dialog).focus({ preventScroll: true });
    }
    const onKey = (event: KeyboardEvent) => {
      if (openLayers[openLayers.length - 1] !== self) return;
      if (event.key === "Escape") {
        // Tells listeners further up (the window) that the sheet took the key.
        event.preventDefault();
        dismiss.current?.();
        return;
      }
      if (event.key !== "Tab") return;
      const stops = inScope();
      if (stops.length === 0) {
        event.preventDefault();
        dialog?.focus({ preventScroll: true });
        return;
      }
      const at = stops.indexOf(document.activeElement as HTMLElement);
      const next = event.shiftKey
        ? at <= 0
          ? stops.length - 1
          : at - 1
        : at === -1 || at === stops.length - 1
          ? 0
          : at + 1;
      event.preventDefault();
      // No preventScroll here: a control that is cut off scrolls into view.
      stops[next]?.focus();
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      // Only the newest layer gives focus back; a lower one that goes while
      // another is open above it leaves focus where it is.
      const back = removeFocusLayer(openLayers, self, (target) =>
        element.contains(target),
      );
      if (back instanceof HTMLElement && back.isConnected) {
        back.focus({ preventScroll: true });
      }
    };
  }, [active]);

  // A swipe down on a touch screen. Content that is scrolled down keeps its own swipe.
  const touchStart = useRef<{ x: number; y: number } | null>(null);
  const onTouchStart = (event: TouchEvent) => {
    const touch = event.touches[0];
    const target = event.target as HTMLElement;
    const scroller = target.closest<HTMLElement>("[data-sheet-scroll]");
    const inUse =
      (scroller !== null && scroller.scrollTop > 0) ||
      target.closest('input[type="range"]') !== null;
    touchStart.current =
      touch && event.touches.length === 1 && !inUse
        ? { x: touch.clientX, y: touch.clientY }
        : null;
  };
  const onTouchEnd = (event: TouchEvent) => {
    const start = touchStart.current;
    const touch = event.changedTouches[0];
    touchStart.current = null;
    if (!start || !touch || phase !== "open") return;
    const down = touch.clientY - start.y;
    if (down >= swipeDistance && Math.abs(touch.clientX - start.x) < down) {
      dismiss.current?.();
    }
  };

  if (phase === "gone") return null;
  return (
    <SheetScope.Provider value={{ shared: active && shared }}>
      <div
        ref={layer}
        onTouchStart={onTouchStart}
        onTouchEnd={onTouchEnd}
        className={cx(
          "absolute inset-[0px] z-[5] flex justify-center",
          lower ? "items-end p-[0px]" : "items-center p-3",
          className,
        )}
      >
        <Scrim
          aria-hidden="true"
          inert={closing}
          onClick={onDismiss}
          className="absolute inset-[0px] [backdrop-filter:blur(calc(var(--s-1)*.75))]"
        />
        {/* While it closes the dimmed layer and the sheet take no touch or
            focus, and the layer itself stays a target that does nothing, so
            a tap on the departing sheet never reaches the page under it. */}
        <div className="contents" inert={closing}>
          {children}
        </div>
      </div>
    </SheetScope.Provider>
  );
}
