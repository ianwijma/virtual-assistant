import { Check } from "@heem/assets/icons";
import { animate, AnimatePresence, usePresence } from "motion/react";
import {
  type ButtonHTMLAttributes,
  createContext,
  type HTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  type Ref,
  type RefObject,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useMotionTokens } from "../../motion";
import { cx, useControlled, useIsReducedMotion } from "../shared/hooks";
import { matchTyped, type MenuMoveKey, nextMenuIndex } from "./menu";

/** Why a menu asks to be closed. */
export type MenuCloseReason = "escape" | "tab" | "select" | "outside";

type MenuContextValue = {
  role: "menu" | "listbox";
  onClose?: (reason: MenuCloseReason) => void;
};
const MenuContext = createContext<MenuContextValue>({ role: "menu" });

const itemSelector = "[data-menu-item]";

// Thick glass with the smaller corner of a menu, with the fallbacks of Glass.
const glass =
  "rounded-md border border-solid border-glass-edge bg-glass-thick " +
  "shadow-[var(--shadow-3),inset_0_1px_0_var(--glass-edge)] " +
  "backdrop-blur-glass backdrop-saturate-[var(--glass-saturate)] " +
  "supports-[not(backdrop-filter:blur(1px))]:backdrop-filter-none " +
  "supports-[not(backdrop-filter:blur(1px))]:bg-glass-flat " +
  "[@media(prefers-reduced-transparency:reduce)]:backdrop-filter-none " +
  "[@media(prefers-reduced-transparency:reduce)]:bg-glass-solid " +
  "[@media(prefers-reduced-transparency:reduce)]:border-line";

/** Keeps an item in view inside the scrolling list. */
function reveal(item: HTMLElement, scroller: HTMLElement | null) {
  if (!scroller) return;
  const top = item.offsetTop;
  const bottom = top + item.offsetHeight;
  if (top < scroller.scrollTop) scroller.scrollTop = top;
  else if (bottom > scroller.scrollTop + scroller.clientHeight) {
    scroller.scrollTop = bottom - scroller.clientHeight;
  }
}

/** True while there is more of the list below what shows. */
function useMoreBelow(ref: RefObject<HTMLElement | null>, enabled: boolean) {
  const [more, setMore] = useState(false);
  useLayoutEffect(() => {
    const scroller = ref.current;
    if (!enabled || !scroller) return;
    const measure = () =>
      setMore(
        scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight > 1,
      );
    measure();
    scroller.addEventListener("scroll", measure, { passive: true });
    const observer = new ResizeObserver(measure);
    observer.observe(scroller);
    return () => {
      scroller.removeEventListener("scroll", measure);
      observer.disconnect();
    };
  }, [ref, enabled]);
  return more;
}

export type MenuProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "role" | "autoFocus"
> & {
  /** What the menu is, for a screen reader. */
  label?: string;
  /** The id of an element that names the menu, instead of `label`. */
  labelledBy?: string;
  /** A list of choices under a select is a `listbox`. */
  role?: "menu" | "listbox";
  /** As narrow as its items. Without it the menu is at least 200 wide. */
  narrow?: boolean;
  /** A long list scrolls inside, cut off at half an item with a fade. */
  scrollable?: boolean;
  /**
   * Where the focus goes when the menu appears: `item` is the chosen item or
   * the first one (for a keyboard), `list` is the menu itself (for a pointer).
   */
  autoFocus?: "item" | "list";
  onClose?: (reason: MenuCloseReason) => void;
  ref?: Ref<HTMLDivElement>;
};

/**
 * The menu: thick glass with its items. Arrows, Home and End move between
 * items, a letter jumps to an item, Enter and Space choose, Escape closes.
 * Open it from a control with `MenuButton`, or place it with `MenuPopup`.
 */
export function Menu({
  label,
  labelledBy,
  role = "menu",
  narrow,
  scrollable,
  autoFocus,
  onClose,
  className,
  children,
  ref,
  id,
  onKeyDown: outerKeyDown,
  ...rest
}: MenuProps) {
  const list = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const typed = useRef({ text: "", timer: 0 });
  const more = useMoreBelow(scroller, Boolean(scrollable));

  const items = () =>
    Array.from(list.current?.querySelectorAll<HTMLElement>(itemSelector) ?? []);
  const focusItem = (item: HTMLElement | undefined) => {
    if (!item) return;
    item.focus({ preventScroll: true });
    reveal(item, scroller.current);
  };

  // Only when it appears.
  useEffect(() => {
    const all = items();
    const open = (item: HTMLElement) =>
      item.getAttribute("aria-disabled") !== "true";
    const chosen = all.find(
      (item) =>
        open(item) &&
        (item.getAttribute("aria-checked") === "true" ||
          item.getAttribute("aria-selected") === "true"),
    );
    // A long list opens at the chosen item.
    if (chosen) reveal(chosen, scroller.current);
    if (autoFocus === "list") list.current?.focus({ preventScroll: true });
    else if (autoFocus === "item") {
      const target = chosen ?? all.find(open);
      // No enabled item: the list itself keeps Escape and Tab working.
      if (target) focusItem(target);
      else list.current?.focus({ preventScroll: true });
    }
  }, []);

  useEffect(() => () => window.clearTimeout(typed.current.timer), []);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    outerKeyDown?.(event);
    if (event.defaultPrevented) return;
    const all = items();
    const disabled = all.map(
      (item) => item.getAttribute("aria-disabled") === "true",
    );
    const from = all.indexOf(document.activeElement as HTMLElement);
    const { key } = event;
    if (
      key === "ArrowDown" ||
      key === "ArrowUp" ||
      key === "Home" ||
      key === "End"
    ) {
      event.preventDefault();
      focusItem(all[nextMenuIndex(disabled, from, key as MenuMoveKey)]);
    } else if (key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onClose?.("escape");
    } else if (key === "Tab") {
      onClose?.("tab");
    } else if (
      key.length === 1 &&
      key !== " " &&
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey
    ) {
      const buffer = typed.current;
      window.clearTimeout(buffer.timer);
      buffer.text += key;
      buffer.timer = window.setTimeout(() => {
        buffer.text = "";
      }, 600);
      const labels = all.map((item) => item.textContent ?? "");
      focusItem(all[matchTyped(labels, disabled, from, buffer.text)]);
    }
  };

  const fade =
    "linear-gradient(to bottom, #000 calc(100% - var(--control-h) * .6), transparent)";

  return (
    <MenuContext.Provider value={{ role, onClose }}>
      <div
        ref={ref}
        data-glass=""
        className={cx(
          "flex flex-col p-1",
          glass,
          !narrow && "min-w-[200px]",
          className,
        )}
        {...rest}
      >
        {/* biome-ignore lint/a11y/noStaticElementInteractions: its role is the menu's or the list's */}
        {/* biome-ignore lint/a11y/useAriaPropsSupportedByRole: its role is the menu's or the list's */}
        <div
          ref={list}
          id={id}
          role={role}
          aria-label={label}
          aria-labelledby={labelledBy}
          tabIndex={-1}
          onKeyDown={onKeyDown}
          className="flex flex-col outline-none"
        >
          {scrollable ? (
            <div
              ref={scroller}
              className="relative max-h-[calc(var(--control-h)*5.5)] overflow-y-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
              style={
                more ? { WebkitMaskImage: fade, maskImage: fade } : undefined
              }
            >
              {children}
            </div>
          ) : (
            children
          )}
        </div>
      </div>
    </MenuContext.Provider>
  );
}

const itemBase =
  "relative flex h-control w-full shrink-0 cursor-pointer select-none items-center gap-2 px-3 text-left " +
  "type-body whitespace-nowrap rounded-[calc(var(--r-md)-var(--s-1))] " +
  "transition-colors duration-fast ease-standard " +
  "outline-none focus-visible:outline-solid focus-visible:outline-focus focus-visible:outline-accent " +
  "focus-visible:[outline-offset:calc(var(--focus-ring)*-1)] " +
  "aria-disabled:pointer-events-none";
const itemDisabled = "text-text-3";
const itemPlain =
  "text-text hover:bg-accent-soft focus:bg-accent-soft " +
  "active:bg-[color-mix(in_srgb,var(--accent)_22%,transparent)]";
// A coloured word never sits straight on glass: the ground is solid.
const itemDanger =
  "bg-glass-solid text-danger " +
  "hover:bg-[color-mix(in_srgb,var(--danger)_8%,var(--glass-solid))] " +
  "focus:bg-[color-mix(in_srgb,var(--danger)_8%,var(--glass-solid))] " +
  "active:bg-[color-mix(in_srgb,var(--danger)_16%,var(--glass-solid))]";

export type MenuItemProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "onSelect"
> & {
  /** An icon before the word. */
  icon?: ReactNode;
  /** The shortcut, in plain words at the end: `Ctrl J`. */
  keyHint?: string;
  /** Set for a list of choices: true marks the chosen one with a tick. */
  chosen?: boolean;
  /** The last item of a group, in the danger colour. */
  danger?: boolean;
  /** Called when the item is chosen; the menu then closes. */
  onSelect?: () => void;
};

export function MenuItem({
  icon,
  keyHint,
  chosen,
  danger,
  disabled,
  onSelect,
  onClick,
  className,
  children,
  ...rest
}: MenuItemProps) {
  const { role, onClose } = useContext(MenuContext);
  const choice = chosen !== undefined;
  const itemRole =
    role === "listbox" ? "option" : choice ? "menuitemradio" : "menuitem";
  return (
    // biome-ignore lint/a11y/useAriaPropsSupportedByRole: aria-checked is set only for the menuitemradio role
    <button
      type="button"
      role={itemRole}
      data-menu-item=""
      tabIndex={-1}
      aria-disabled={disabled || undefined}
      aria-checked={itemRole === "menuitemradio" ? chosen : undefined}
      aria-selected={itemRole === "option" ? chosen : undefined}
      onPointerMove={(event) => {
        // The item under the pointer takes the focus, so one item is lit.
        if (!disabled && document.activeElement !== event.currentTarget) {
          event.currentTarget.focus({ preventScroll: true });
        }
      }}
      onClick={(event) => {
        if (disabled) return;
        onClick?.(event);
        onSelect?.();
        onClose?.("select");
      }}
      className={cx(
        itemBase,
        disabled ? itemDisabled : danger ? itemDanger : itemPlain,
        chosen && "[font-weight:600]!",
        className,
      )}
      {...rest}
    >
      {icon ? (
        <span
          className={cx(
            "flex shrink-0 [&>svg]:size-icon-sm!",
            disabled ? "text-text-3" : danger ? "text-danger" : "text-text-2",
          )}
        >
          {icon}
        </span>
      ) : null}
      {children}
      {keyHint ? (
        <span className="type-label ml-auto pl-4 text-text-2">{keyHint}</span>
      ) : null}
      {choice ? (
        <span
          aria-hidden="true"
          className={cx(
            "ml-auto flex pl-4 text-text [&>svg]:size-icon-sm!",
            "[transition:opacity_var(--t-fast)_var(--ease),scale_var(--t-base)_var(--spring)]",
            chosen
              ? "scale-100 opacity-100"
              : "scale-50 opacity-0 motion-reduce:scale-100 in-[.reduced-motion]:scale-100",
          )}
        >
          <Check />
        </span>
      ) : null}
    </button>
  );
}

/** A small heading for a group, only where the group needs explaining. */
export function MenuHeading({
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      role="presentation"
      className={cx(
        "type-caption px-3 pt-2 pb-1 text-text-2 uppercase [letter-spacing:.04em]!",
        className,
      )}
      {...rest}
    />
  );
}

/** The divider between groups: the only line a menu has. */
export function MenuSeparator({ className }: { className?: string }) {
  return (
    <hr
      className={cx("mx-2 my-1 h-[1px] shrink-0 border-0 bg-line", className)}
    />
  );
}

export type MenuOpening = "unfold" | "grow";

export type MenuPopupProps = Omit<MenuProps, "ref" | "narrow" | "onClose"> & {
  open: boolean;
  /** The control the menu opens out of. */
  anchorRef: RefObject<HTMLElement | null>;
  onClose: (reason: MenuCloseReason) => void;
  /** Which edge of the control the menu lines up with. */
  align?: "start" | "end";
  /** As wide as the control, as a select list is. */
  matchWidth?: boolean;
  /** `grow` is the fallback: it grows from the edge of the control. */
  opening?: MenuOpening;
};

/**
 * A menu placed under its control (or over it when there is no room below),
 * unfolding out of the control as it opens and folding back as it closes.
 * Put it, with the control, in an element that is `relative`.
 */
export function MenuPopup(props: MenuPopupProps) {
  const { open, ...rest } = props;
  // A fresh key for every opening: a sheet that is still folding away is never
  // brought back (its exit left it unclickable), a new one opens beside it.
  const [seenOpen, setSeenOpen] = useState(open);
  const [opening, setOpening] = useState(0);
  if (open !== seenOpen) {
    setSeenOpen(open);
    if (open) setOpening(opening + 1);
  }
  return (
    <AnimatePresence>
      {open ? <MenuSheet key={`sheet-${opening}`} {...rest} /> : null}
    </AnimatePresence>
  );
}

const reach = 24;
const reachBelow = 70;

function MenuSheet({
  anchorRef,
  onClose,
  align = "start",
  matchWidth,
  opening = "unfold",
  className,
  ...menuProps
}: Omit<MenuPopupProps, "open">) {
  const t = useMotionTokens();
  const timings = useRef(t);
  timings.current = t;
  const reducedNow = useRef(false);
  reducedNow.current = useIsReducedMotion();
  const sheet = useRef<HTMLDivElement>(null);
  const leave = useRef<(() => Promise<unknown>) | null>(null);
  const [isPresent, safeToRemove] = usePresence();
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  // Measure the control and the menu, then play the opening.
  useLayoutEffect(() => {
    const el = sheet.current;
    const anchor = anchorRef.current;
    const list = el?.firstElementChild as HTMLElement | null;
    if (!el || !anchor || !list) return;
    const t = timings.current;
    const box = anchor.getBoundingClientRect();
    const style = getComputedStyle(el);
    const gap = Number.parseFloat(style.marginTop) || 0;
    const radius = Number.parseFloat(style.borderTopLeftRadius) || 0;
    const width = el.offsetWidth;
    const height = el.offsetHeight;
    const controlRadius =
      Number.parseFloat(getComputedStyle(anchor).borderTopLeftRadius) || 0;

    // Under the control, or over it where there is more room.
    const below = window.innerHeight - box.bottom - gap;
    const up = height > below && box.top - gap > below;
    if (up) {
      el.style.top = "auto";
      el.style.bottom = "100%";
      el.style.marginTop = "0px";
      el.style.marginBottom = `${gap}px`;
    }

    type Playing = ReturnType<typeof animate>;
    const playing: Playing[] = [];
    const run = (...started: Playing[]) => {
      playing.push(...started);
      return Promise.all(started);
    };
    el.style.pointerEvents = "";

    const fits =
      typeof CSS !== "undefined" &&
      CSS.supports("clip-path", "inset(0 round 4px)");
    const reduced = reducedNow.current;

    if (reduced) {
      run(animate(el, { opacity: [0, 1] }, { duration: t.base }));
      leave.current = () =>
        run(animate(el, { opacity: 0 }, { duration: t.base }));
    } else if (opening === "grow" || !fits) {
      const side = align === "end" ? "right" : "left";
      el.style.transformOrigin = matchWidth
        ? `50% ${up ? "100%" : "0"}`
        : `${up ? "bottom" : "top"} ${side}`;
      run(
        animate(el, { scale: [0.92, 1] }, { duration: t.base, ease: t.spring }),
        animate(el, { opacity: [0, 1] }, { duration: t.base, ease: t.ease }),
      );
      leave.current = () =>
        run(
          animate(el, { scale: 0.92 }, { duration: t.fast, ease: t.ease }),
          animate(el, { opacity: 0 }, { duration: t.fast, ease: t.ease }),
        );
    } else {
      // The shape starts as the control (its size, place and corner) and
      // opens out to the menu, with the light overshoot.
      const slack = Math.max(0, width - box.width);
      const right = align === "end" ? 0 : slack;
      const left = align === "end" ? slack : 0;
      const cut = height - box.height;
      const closedClip = up
        ? `inset(${cut}px ${right}px 0px ${left}px round ${controlRadius}px)`
        : `inset(0px ${right}px ${cut}px ${left}px round ${controlRadius}px)`;
      const openClip = up
        ? `inset(-${reachBelow}px -${reach}px -${reach}px -${reach}px round ${radius}px)`
        : `inset(-${reach}px -${reach}px -${reachBelow}px -${reach}px round ${radius}px)`;
      const shift = (box.height + gap) * (up ? 1 : -1);
      let leaving = false;
      el.style.clipPath = closedClip;
      list.style.opacity = "0";
      run(
        animate(
          el,
          { clipPath: [closedClip, openClip] },
          { duration: t.slow, ease: t.spring },
        ),
        animate(el, { y: [shift, 0] }, { duration: t.slow, ease: t.ease }),
        animate(
          list,
          { opacity: [0, 1] },
          { duration: t.base, delay: t.fast, ease: t.ease },
        ),
      ).then(() => {
        // The shadow is no longer cut once the menu is open.
        if (!leaving) el.style.clipPath = "none";
      });
      leave.current = () => {
        leaving = true;
        playing.forEach((one) => {
          one.stop();
        });
        el.style.clipPath = openClip;
        return run(
          animate(
            el,
            { clipPath: closedClip },
            { duration: t.base, ease: t.ease },
          ),
          animate(el, { y: shift }, { duration: t.base, ease: t.ease }),
          animate(list, { opacity: 0 }, { duration: t.fast, ease: t.ease }),
        );
      };
    }
    return () => {
      for (const one of playing) one.stop();
    };
  }, []);

  // Closing: fold back, then let go.
  useEffect(() => {
    if (isPresent) return;
    if (sheet.current) sheet.current.style.pointerEvents = "none";
    const folding = leave.current?.();
    if (!folding) return safeToRemove?.();
    folding.then(() => safeToRemove?.());
  }, [isPresent, safeToRemove]);

  // A press outside closes it. The control itself toggles.
  useEffect(() => {
    if (!isPresent) return;
    const press = (event: PointerEvent) => {
      const target = event.target as Node;
      if (
        sheet.current?.contains(target) ||
        anchorRef.current?.contains(target)
      )
        return;
      closeRef.current("outside");
    };
    document.addEventListener("pointerdown", press, true);
    return () => document.removeEventListener("pointerdown", press, true);
  }, [isPresent, anchorRef]);

  return (
    <Menu
      ref={sheet}
      narrow={matchWidth}
      onClose={onClose}
      className={cx(
        "absolute top-full z-50 mt-1",
        align === "end" ? "right-[0]" : "left-[0]",
        matchWidth && "w-full",
        className,
      )}
      {...menuProps}
      // Only the sheet that is open owns the id the control points at.
      id={isPresent ? menuProps.id : undefined}
      // A sheet that is going away takes no key and no press.
      inert={!isPresent}
    />
  );
}

export type MenuTriggerProps = {
  /** A callback ref: it fits the `ref` of a `Button` or of any element. */
  ref: (element: HTMLElement | null) => void;
  onClick: (event: { detail: number }) => void;
  onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
  "aria-haspopup": "menu";
  "aria-expanded": boolean;
  "aria-controls"?: string;
};

export type MenuButtonProps = {
  /** The control that opens the menu: spread the props onto it. */
  trigger: (props: MenuTriggerProps) => ReactNode;
  /** What the menu is, for a screen reader. */
  label: string;
  /** The items. */
  children: ReactNode;
  align?: "start" | "end";
  open?: boolean;
  defaultOpen?: boolean;
  onOpenChange?: (open: boolean) => void;
  opening?: MenuOpening;
  /** Goes on the element that holds the control and its menu. */
  className?: string;
};

/**
 * A control with its menu. It opens on a press or on Enter, Space or the
 * arrow keys, closes on a choice, Escape or a press outside, and gives the
 * focus back to the control.
 */
export function MenuButton({
  trigger,
  label,
  children,
  align = "start",
  open: openProp,
  defaultOpen,
  onOpenChange,
  opening,
  className,
}: MenuButtonProps) {
  const [open, setOpen] = useControlled(
    openProp,
    defaultOpen ?? false,
    onOpenChange,
  );
  const anchor = useRef<HTMLElement | null>(null);
  const anchorRef = useCallback((element: HTMLElement | null) => {
    anchor.current = element;
  }, []);
  const menuId = useId();
  // Opened with a keyboard, the focus goes to an item; by a pointer, to the menu.
  const [byKeyboard, setByKeyboard] = useState(false);

  const close = useCallback(
    (reason: MenuCloseReason) => {
      setOpen(false);
      if (reason !== "outside") anchor.current?.focus();
    },
    [setOpen],
  );

  return (
    <div className={cx("relative inline-flex", className)}>
      {trigger({
        ref: anchorRef,
        "aria-haspopup": "menu",
        "aria-expanded": open,
        "aria-controls": open ? menuId : undefined,
        onClick: (event) => {
          setByKeyboard(event.detail === 0);
          setOpen(!open);
        },
        onKeyDown: (event) => {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") {
            event.preventDefault();
            setByKeyboard(true);
            setOpen(true);
          }
        },
      })}
      <MenuPopup
        id={menuId}
        open={open}
        anchorRef={anchor}
        onClose={close}
        align={align}
        opening={opening}
        label={label}
        autoFocus={byKeyboard ? "item" : "list"}
      >
        {children}
      </MenuPopup>
    </div>
  );
}
