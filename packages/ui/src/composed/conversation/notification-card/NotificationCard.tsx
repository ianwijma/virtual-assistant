import { CaretUp } from "@heem/assets/icons";
import {
  type ButtonHTMLAttributes,
  type CSSProperties,
  type HTMLAttributes,
  type ReactNode,
  type Ref,
  useEffect,
  useRef,
} from "react";
import { Chip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { RowTime } from "../../../core/row/Row";
import { cx, useControlled } from "../../../core/shared/hooks";
import { Glass, type GlassProps } from "../../../core/surface/Surface";
import { opensTheList, stackExtent, stackPlace } from "./stack";

// The measures of the stack, set on the stack and on a lone card.
// Card: 340 wide, 72 high (68 compact), 8 apart; deck edges 12 apart; pill room 36.
const measures =
  "[--ncard-w:calc(var(--s-16)_*_5_+_var(--s-5))] " +
  "[--ncard-h:calc(var(--s-12)_+_var(--s-6))] in-[.compact]:[--ncard-h:calc(var(--s-12)_+_var(--s-5))] " +
  "[--ncard-step:calc(var(--ncard-h)_+_var(--s-2))] " +
  "[--ncard-peek:var(--s-3)] " +
  "[--ncard-pill:calc(var(--s-8)_+_var(--s-1))]";

export type NotificationCardState = "asking" | "expired";

export type NotificationCardProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** The kind of the notification, as an icon (never a character). */
  icon: ReactNode;
  /** The name of the source. Cut with dots on one line. */
  title: ReactNode;
  /** The time, such as "now" or "2 m". A state takes its place. */
  time?: ReactNode;
  /** One line of text, in the secondary colour. Cut with dots. */
  text: ReactNode;
  /**
   * `asking` stays until answered and shows the chip "Needs an answer".
   * `expired` shows the chip "Expired" and dims the whole card.
   */
  state?: NotificationCardState;
  /** Where the screen cannot blur: a flat tint, or a solid ground. */
  fallback?: GlassProps["fallback"];
};

/**
 * The card at the top right of a screen from 600 wide: a glass card with an
 * icon, a title and a time, then one line of text. It has no buttons: it is
 * answered in Notifications.
 */
export function NotificationCard({
  icon,
  title,
  time,
  text,
  state,
  fallback,
  className,
  ...rest
}: NotificationCardProps) {
  return (
    <Glass
      fallback={fallback}
      className={cx(
        measures,
        "box-border flex h-[var(--ncard-h)] w-[var(--ncard-w)] min-w-[0] max-w-full flex-col justify-center gap-[2px] p-3",
        state === "expired" && "opacity-[.55]",
        className,
      )}
      {...rest}
    >
      <div className="flex min-w-[0] items-center gap-2">
        <span className="flex flex-none text-text-2">{icon}</span>
        <span className="type-body-strong min-w-[0] flex-1 truncate">
          {title}
        </span>
        {state === "asking" ? (
          <NoteChip kind="warning">Needs an answer</NoteChip>
        ) : state === "expired" ? (
          <NoteChip>Expired</NoteChip>
        ) : (
          <RowTime className="flex-none">{time}</RowTime>
        )}
      </div>
      <span className="type-label min-w-[0] truncate text-text-2">{text}</span>
    </Glass>
  );
}

// The chip in the header is 20 high, on the line of the time.
function NoteChip({
  kind,
  children,
}: {
  kind?: "warning";
  children: ReactNode;
}) {
  return (
    <Chip
      kind={kind}
      dot
      className="-my-1 h-[var(--s-5)]! flex-none gap-1! px-2!"
    >
      {children}
    </Chip>
  );
}

export type NotificationShowLessProps =
  ButtonHTMLAttributes<HTMLButtonElement> & {
    ref?: Ref<HTMLButtonElement>;
  };

/** The small "Show less" pill above the first card of the opened list. */
export function NotificationShowLess({
  className,
  ...rest
}: NotificationShowLessProps) {
  return (
    <Glass
      thick
      className="inline-flex h-[calc(var(--s-6)+var(--s-1))] rounded-full! p-[0]"
    >
      <button
        type="button"
        className={cx(
          "type-label inline-flex h-full cursor-pointer items-center gap-1 rounded-full border-0 bg-transparent pr-3 pl-2 text-text-2",
          "transition-colors duration-fast ease-standard hover:text-text active:text-text",
          "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent",
          className,
        )}
        {...rest}
      >
        <Icon icon={CaretUp} small />
        Show less
      </button>
    </Glass>
  );
}

export type NotificationEntry = NotificationCardProps & {
  /** A stable key, so a card keeps its place while others come and go. */
  id: string;
};

export type NotificationStackProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children"
> & {
  /** The notifications, the newest first. */
  notifications: NotificationEntry[];
  /** Where the screen cannot blur, for every card. */
  fallback?: GlassProps["fallback"];
  /** The list is open: every card, one under another. */
  open?: boolean;
  defaultOpen?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Every touch goes through the cards too, such as while a question waits. */
  untouchable?: boolean;
};

/**
 * The stack at the top right: three cards, the newest on top, then the edges
 * of the deck. A touch on the third opens them all as one long list that
 * closes with the "Show less" pill, Esc or a touch outside. Nothing here
 * times a card out: the client removes a card after about 8 seconds, and
 * not while the list is open.
 */
export function NotificationStack({
  notifications,
  fallback,
  open: openProp,
  defaultOpen,
  onOpenChange,
  untouchable,
  className,
  style,
  ...rest
}: NotificationStackProps) {
  const [open, setOpen] = useControlled(
    openProp,
    defaultOpen ?? false,
    onOpenChange,
  );
  const root = useRef<HTMLDivElement>(null);
  const count = notifications.length;
  const isOpen = open && count > 0;
  // A keyboard open or close moves the focus: the button it was on is gone.
  const showLess = useRef<HTMLButtonElement>(null);
  const focusNext = useRef<"pill" | "trigger" | null>(null);

  useEffect(() => {
    const next = focusNext.current;
    focusNext.current = null;
    if (next === "pill" && isOpen) showLess.current?.focus();
    else if (next === "trigger" && !isOpen) {
      root.current?.querySelector<HTMLElement>("[data-stack-trigger]")?.focus();
    }
  }, [isOpen]);

  // An open list folds with Esc and with a touch outside it.
  useEffect(() => {
    if (!isOpen) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        // Tells listeners further up (the window) that the list took the key.
        event.preventDefault();
        if (root.current?.contains(document.activeElement)) {
          focusNext.current = "trigger";
        }
        setOpen(false);
      }
    };
    const onPress = (event: PointerEvent) => {
      if (root.current && !root.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPress);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPress);
    };
  }, [isOpen, setOpen]);

  const extent = stackExtent(count, isOpen);
  const pill = isOpen ? "var(--ncard-pill)" : "0px";
  return (
    <div
      ref={root}
      className={cx(
        measures,
        "relative w-[var(--ncard-w)] max-w-full",
        // The open list is bounded by its place and scrolls; the pill stays in view.
        isOpen && "max-h-full overflow-y-auto [scrollbar-width:thin]",
        // Closed, only the cards take a touch: what lies in a gap between them,
        // or under a stack without cards, can be pressed. The open list takes
        // them all, for its scrollbar and the wheel; a press beside it closes it.
        isOpen && !untouchable ? "pointer-events-auto" : "pointer-events-none",
        className,
      )}
      style={
        {
          height: `calc(${pill} + var(--ncard-h) + ${extent.steps} * var(--ncard-step) + ${extent.peeks} * var(--ncard-peek))`,
          "--ncard-top": pill,
          ...style,
        } as CSSProperties
      }
      {...rest}
    >
      {isOpen ? (
        <div className="sticky top-[0px] z-[150] flex h-[0] justify-center">
          <NotificationShowLess
            ref={showLess}
            onClick={(event) => {
              if (event.detail === 0) focusNext.current = "trigger";
              setOpen(false);
            }}
          />
        </div>
      ) : null}
      {notifications.map(({ id, ...card }, rank) => {
        const place = stackPlace(rank, isOpen);
        const whole = place.kind === "card";
        return (
          <div
            key={id}
            aria-hidden={whole ? undefined : true}
            inert={!whole}
            className={cx(
              "absolute top-[0px] left-[0px] w-full origin-top",
              whole && !untouchable && "pointer-events-auto",
              "[transition:transform_var(--t-slow)_var(--spring),opacity_var(--t-base)_var(--ease)]",
              "motion-reduce:transition-none in-[.reduced-motion]:transition-none",
            )}
            style={{
              transform: `translateY(calc(var(--ncard-top) + ${place.steps} * var(--ncard-step) + ${place.peeks} * var(--ncard-peek))) scaleX(${place.scale})`,
              opacity: place.opacity,
              zIndex: 100 - rank,
            }}
          >
            <NotificationCard
              fallback={fallback}
              {...card}
              className={cx(
                "w-full!",
                !whole && "[&>*]:opacity-0",
                card.className,
              )}
            />
            {opensTheList(count, rank, isOpen) ? (
              <button
                type="button"
                aria-label="Show all notifications"
                data-stack-trigger=""
                onClick={(event) => {
                  if (event.detail === 0) focusNext.current = "pill";
                  setOpen(true);
                }}
                className="absolute inset-[0px] cursor-pointer rounded-lg border-0 bg-transparent outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent"
              />
            ) : null}
          </div>
        );
      })}
    </div>
  );
}
