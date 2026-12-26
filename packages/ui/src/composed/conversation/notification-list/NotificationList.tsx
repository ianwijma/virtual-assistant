import {
  Alarm,
  ArrowRight,
  Check,
  ClockCountdown,
  Eye,
} from "@heem/assets/icons";
import {
  Children,
  type HTMLAttributes,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { Dot } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { EmptyLine, Label } from "../../../core/label/Label";
import {
  type MenuCloseReason,
  MenuHeading,
  MenuItem,
  MenuPopup,
} from "../../../core/menu/Menu";
import { List, Row, type RowProps, RowTime } from "../../../core/row/Row";
import { cx, useControlled } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";
import { needYouLabel } from "./count";
import { rowShortcut } from "./shortcut";

// The widest the list is on a wide page: s-16 ten times, 640.
const listWidth = "max-w-[calc(var(--s-16)_*_10)]";

export type NotificationListProps = HTMLAttributes<HTMLDivElement> & {
  /** From 600 up the list is at most 640 wide. */
  wide?: boolean;
};

/** The three sections, one under another: Needs attention, Being worked on, Settled. */
export function NotificationList({
  wide,
  className,
  ...rest
}: NotificationListProps) {
  return (
    <div
      className={cx(
        "flex min-w-[0] flex-col gap-3",
        wide && `w-full ${listWidth}`,
        className,
      )}
      {...rest}
    />
  );
}

export type NotificationListHeadProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** The icon in its box, such as the house. */
  icon: ReactNode;
  /** "Overview" in the phone and tablet app, "Notifications" on the desktop. */
  title: ReactNode;
  /** How many items need the person. With none the chip is not there. */
  count?: number;
  /** The sentence under the title. */
  sentence?: ReactNode;
};

/** The head of the list from 600 up: icon, title, the chip that counts, one sentence. */
export function NotificationListHead({
  icon,
  title,
  count = 0,
  sentence,
  className,
  ...rest
}: NotificationListHeadProps) {
  const label = needYouLabel(count);
  return (
    <div
      className={cx("flex min-w-[0] items-start gap-4 pt-2 pb-3", className)}
      {...rest}
    >
      <IconBox large className="mt-1">
        {icon}
      </IconBox>
      <div className="flex min-w-[0] flex-1 flex-col gap-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h2 className="m-[0] min-w-[0] [overflow-wrap:anywhere] type-display text-text in-[.compact]:type-title">
            {title}
          </h2>
          {label ? <Chip kind="accent">{label}</Chip> : null}
        </div>
        {sentence ? (
          <p className="m-[0] max-w-[64ch] type-body text-text-2">{sentence}</p>
        ) : null}
      </div>
    </div>
  );
}

export type NotificationSectionProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** "Needs attention", "Being worked on" or "Settled". */
  title: ReactNode;
  /** Needs attention: a warning dot before the words. */
  attention?: boolean;
  /** The children are `NotificationDay` groups, not rows (Settled). */
  byDay?: boolean;
  /** The sentence of an empty section. */
  emptyText?: ReactNode;
};

/** One section: its label, then its cards, or one sentence when it is empty. */
export function NotificationSection({
  title,
  attention,
  byDay,
  emptyText = "Nothing needs you right now.",
  className,
  children,
  ...rest
}: NotificationSectionProps) {
  const empty = Children.toArray(children).length === 0;
  return (
    <div className={cx("flex min-w-[0] flex-col gap-1", className)} {...rest}>
      <Label
        icon={attention ? <Dot kind="warning" /> : undefined}
        className="px-1!"
      >
        {title}
      </Label>
      {empty ? (
        <EmptyLine className="px-1! py-2!">{emptyText}</EmptyLine>
      ) : byDay ? (
        children
      ) : (
        <List kind="float">{children}</List>
      )}
    </div>
  );
}

export type NotificationDayProps = HTMLAttributes<HTMLDivElement> & {
  /** "Today", "Yesterday", then the date, such as "Friday 27 November". */
  label: ReactNode;
};

/** A day of Settled: its word, then its dimmed cards. */
export function NotificationDay({
  label,
  className,
  children,
  ...rest
}: NotificationDayProps) {
  return (
    <div className={cx("flex flex-col gap-1", className)} {...rest}>
      <Label kind="day" className="px-1! pt-3!">
        {label}
      </Label>
      <List kind="float">{children}</List>
    </div>
  );
}

export type NotificationListQuietProps = HTMLAttributes<HTMLDivElement>;

/** When all three sections are empty: one sentence, centred in the list. */
export function NotificationListQuiet({
  className,
  children = "You are all caught up, and nothing is running.",
  ...rest
}: NotificationListQuietProps) {
  return (
    <div
      className={cx(
        "flex flex-1 items-center justify-center p-6 text-center",
        className,
      )}
      {...rest}
    >
      <EmptyLine className="max-w-[34ch] p-[0]">{children}</EmptyLine>
    </div>
  );
}

/** The three sections an item can be moved between. */
export type NotificationSectionName = "attention" | "working" | "settled";

const sectionNames: [NotificationSectionName, string][] = [
  ["attention", "Needs attention"],
  ["working", "Being worked on"],
  ["settled", "Settled"],
];

/** Which menu of an item is open: none, its own, or its own and Move to. */
export type NotificationItemMenu = "closed" | "item" | "move";

export type NotificationItemProps = Omit<RowProps, "float" | "fresh"> & {
  /** A new notification: the soft accent and the chip "New" at the end. */
  fresh?: boolean;
  /** With `fresh`: false keeps the soft accent and leaves out the chip. */
  chip?: boolean;
  /** From 600 up the items are plain cards on a plain page; on a narrow screen glass. */
  plain?: boolean;
  /** Acknowledge: the first menu item. Give it only for an item that needs no reply. */
  onAcknowledge?: () => void;
  /** Snooze until later: the menu item and Ctrl L (until tomorrow morning). */
  onSnooze?: () => void;
  /** Mark as settled: the menu item and Ctrl D. */
  onSettle?: () => void;
  /** Move to one of the three sections, from the menu. */
  onMoveTo?: (section: NotificationSectionName) => void;
  /** The section the item is in: it is in bold in the Move to menu. */
  section?: NotificationSectionName;
  /** The menu that is open. Held by a touch, right-clicked, or Shift F10 opens it. */
  menu?: NotificationItemMenu;
  defaultMenu?: NotificationItemMenu;
  onMenuChange?: (menu: NotificationItemMenu) => void;
};

/** How long a touch is held before the menu opens, in milliseconds. */
const holdTime = 500;
/** How far a held touch may drift, in pixels. */
const holdDrift = 10;
/** How far the Move to menu reaches past the row's right edge: its 200 and an 8 gap. */
const moveReach = 208;

/**
 * One item of the list: the core card row. A snoozed or settled item is
 * `dimmed`. Its end is a time, a Stop or Pause button or the answer buttons.
 * With `onSnooze`, `onSettle` or `onMoveTo` it also has the menu for moving it
 * by hand (a held touch or a right-click) and the keys Ctrl D and Ctrl L.
 */
export function NotificationItem({
  onAcknowledge,
  onSnooze,
  onSettle,
  onMoveTo,
  section,
  menu,
  defaultMenu,
  onMenuChange,
  ...row
}: NotificationItemProps) {
  const [open, setOpen] = useControlled(
    menu,
    defaultMenu ?? "closed",
    onMenuChange,
  );
  const holder = useRef<HTMLDivElement>(null);
  const hold = useRef({ timer: 0, x: 0, y: 0, fired: false });
  const [byKeyboard, setByKeyboard] = useState(false);
  const [beside, setBeside] = useState(true);
  // Choosing Move to closes the menu it is in; the second menu must stay.
  const moving = useRef(false);
  const acts = Boolean(onAcknowledge || onSnooze || onSettle || onMoveTo);

  useEffect(() => () => window.clearTimeout(hold.current.timer), []);

  if (!acts) return <ItemRow {...row} />;

  const close = (reason: MenuCloseReason) => {
    if (reason === "select" && moving.current) {
      moving.current = false;
      return;
    }
    setOpen("closed");
    if (reason !== "outside") {
      holder.current?.querySelector<HTMLElement>("button")?.focus();
    }
  };
  const inMenu = (target: EventTarget) =>
    (target as HTMLElement).closest("[data-item-menu]") !== null;
  const show = (keyboard: boolean) => {
    setByKeyboard(keyboard);
    setOpen("item");
  };
  const stopHold = () => window.clearTimeout(hold.current.timer);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the row inside holds the real button; this takes its right-click, hold and keys
    <div
      ref={holder}
      className="relative"
      onContextMenu={(event) => {
        if (inMenu(event.target)) return;
        event.preventDefault();
        show(false);
      }}
      onPointerDown={(event) => {
        if (event.pointerType !== "touch" || inMenu(event.target)) return;
        hold.current.x = event.clientX;
        hold.current.y = event.clientY;
        hold.current.fired = false;
        stopHold();
        hold.current.timer = window.setTimeout(() => {
          hold.current.fired = true;
          show(false);
        }, holdTime);
      }}
      onPointerMove={(event) => {
        if (
          Math.hypot(
            event.clientX - hold.current.x,
            event.clientY - hold.current.y,
          ) > holdDrift
        ) {
          stopHold();
        }
      }}
      onPointerUp={stopHold}
      onPointerCancel={() => {
        stopHold();
        hold.current.fired = false;
      }}
      onClickCapture={(event) => {
        if (inMenu(event.target)) return;
        // The touch that held the row, or a press while a menu is open, is not a tap.
        if (hold.current.fired || open !== "closed") {
          event.preventDefault();
          event.stopPropagation();
          if (!hold.current.fired) setOpen("closed");
          hold.current.fired = false;
        }
      }}
      onKeyDown={(event) => {
        if (inMenu(event.target)) return;
        if (
          event.key === "ContextMenu" ||
          (event.shiftKey && event.key === "F10")
        ) {
          event.preventDefault();
          show(true);
        } else {
          const action = rowShortcut({
            key: event.key,
            ctrlKey: event.ctrlKey,
            shiftKey: event.shiftKey,
            altKey: event.altKey,
            metaKey: event.metaKey,
            target: event.target as HTMLElement,
          });
          if (action === "settle" && onSettle) {
            event.preventDefault();
            onSettle();
          } else if (action === "snooze" && onSnooze) {
            event.preventDefault();
            onSnooze();
          }
        }
      }}
    >
      <ItemRow {...row} selected={row.selected || open !== "closed"} />
      <MenuPopup
        // On a phone the move menu takes its place, so none of it shows through.
        open={beside ? open !== "closed" : open === "item"}
        anchorRef={holder}
        onClose={close}
        align="end"
        label="Item"
        autoFocus={byKeyboard ? "item" : "list"}
        data-item-menu=""
        // Inside the glass of a column its own blur sees nothing: a solid ground.
        className="w-[220px] bg-glass-solid!"
        style={{ right: "var(--s-6)" }}
      >
        {onAcknowledge ? (
          <MenuItem icon={<Icon icon={Eye} small />} onSelect={onAcknowledge}>
            Acknowledge
          </MenuItem>
        ) : null}
        {onSnooze ? (
          <MenuItem
            icon={<Icon icon={ClockCountdown} small />}
            onSelect={onSnooze}
          >
            Snooze until later
          </MenuItem>
        ) : null}
        {onSettle ? (
          <MenuItem icon={<Icon icon={Check} small />} onSelect={onSettle}>
            Mark as settled
          </MenuItem>
        ) : null}
        {onMoveTo ? (
          <MenuItem
            className={open === "move" ? "bg-accent-soft!" : undefined}
            icon={<Icon icon={ArrowRight} small />}
            onSelect={() => {
              moving.current = true;
              // Beside the first menu when the room is there; else in its place.
              const edge = holder.current?.getBoundingClientRect().right ?? 0;
              setBeside(edge + moveReach <= window.innerWidth);
              setOpen("move");
            }}
          >
            Move to…
          </MenuItem>
        ) : null}
      </MenuPopup>
      <MenuPopup
        open={open === "move" && Boolean(onMoveTo)}
        anchorRef={holder}
        onClose={close}
        align="end"
        label="Move to"
        autoFocus={byKeyboard ? "item" : "list"}
        data-item-menu=""
        className="w-[200px] bg-glass-solid!"
        style={{
          right: beside ? "calc(var(--s-16) * -3 - var(--s-4))" : "var(--s-6)",
          // Beside the first menu it sits a little lower, as the page draws it.
          marginTop: beside ? "var(--s-6)" : undefined,
        }}
      >
        <MenuHeading>Move to</MenuHeading>
        {sectionNames.map(([name, label]) => (
          <MenuItem
            key={name}
            aria-current={section === name || undefined}
            className={section === name ? "[font-weight:600]!" : undefined}
            onSelect={() => onMoveTo?.(name)}
          >
            {label}
          </MenuItem>
        ))}
      </MenuPopup>
    </div>
  );
}

function ItemRow({
  fresh,
  chip = true,
  plain,
  end,
  className,
  ...rest
}: Omit<
  NotificationItemProps,
  | "onAcknowledge"
  | "onSnooze"
  | "onSettle"
  | "onMoveTo"
  | "section"
  | "menu"
  | "defaultMenu"
  | "onMenuChange"
>) {
  const ends =
    fresh && chip ? (
      <>
        {end}
        <Chip kind="accent">New</Chip>
      </>
    ) : (
      end
    );
  if (!plain) {
    return (
      <Row float fresh={fresh} end={ends} className={className} {...rest} />
    );
  }
  return (
    <div
      className={cx(
        "overflow-hidden rounded-lg border border-line border-solid bg-control",
        fresh &&
          "[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)]",
      )}
    >
      <Row end={ends} className={cx("px-3!", className)} {...rest} />
    </div>
  );
}

export type SnoozedLineProps = {
  /** One word for the kind of thing: "Reminder", "Email" or "Question". */
  kind: string;
  /** The time, in the person's own clock format, such as "8:00". */
  until: string;
};

/** The second line of a snoozed item: the small alarm, "Reminder snoozed until 8:00". */
export function SnoozedLine({ kind, until }: SnoozedLineProps) {
  return (
    <span className="flex items-center gap-1">
      <Icon
        icon={Alarm}
        style={{ width: "var(--s-3)", height: "var(--s-3)" }}
      />
      <span className="min-w-[0] truncate">{`${kind} snoozed until ${until}`}</span>
    </span>
  );
}

export type RefusedChangeProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** The kind of the change, as an icon. */
  icon: ReactNode;
  /** The name of the record that was not changed, such as "Milk". */
  recordName: string;
  time?: ReactNode;
  /** The person's own value. */
  yours: ReactNode;
  /** From 600 up it is a plain card; on a narrow screen glass. */
  plain?: boolean;
} & (
    | {
        /**
         * Who changed it first, such as "Sam", or in words, such as "another
         * device". Left out: nobody did, such as a timer that rang.
         */
        person?: string;
        /** The value that stands. */
        stands: ReactNode;
        onKeep?: () => void;
        onUseMine?: () => void;
      }
    | {
        /** Why it was refused, when there is no other value to show. */
        reason: string;
        onDismiss?: () => void;
      }
  );

/**
 * A refused change: a large card in Needs attention. It shows both values and
 * two buttons, or the person's own value alone with Dismiss.
 */
export function RefusedChange({
  icon,
  recordName,
  time,
  yours,
  plain,
  className,
  ...other
}: RefusedChangeProps) {
  let sentence: ReactNode;
  let values: ReactNode;
  let buttons: ReactNode;
  let rest: HTMLAttributes<HTMLDivElement>;
  if ("reason" in other) {
    const { reason, onDismiss, ...attributes } = other;
    rest = attributes;
    sentence = reason;
    values = <Value word="Yours">{yours}</Value>;
    buttons = (
      <Button onClick={onDismiss} className="flex-1">
        Dismiss
      </Button>
    );
  } else {
    const { person, stands, onKeep, onUseMine, ...attributes } = other;
    rest = attributes;
    sentence =
      person === undefined
        ? "It changed before yours arrived."
        : `${person.charAt(0).toUpperCase()}${person.slice(1)} changed it first, so ${person}’s value stands.`;
    values = (
      <div className="grid grid-cols-2 gap-2">
        <Value word="Yours">{yours}</Value>
        <Value word="Stands">{stands}</Value>
      </div>
    );
    buttons = (
      <>
        <Button kind="primary" onClick={onKeep} className="flex-1">
          {person === undefined ? "Keep what stands" : `Keep ${person}’s`}
        </Button>
        <Button onClick={onUseMine} className="flex-1">
          Use mine
        </Button>
      </>
    );
  }
  const body = (
    <>
      <div className="flex min-w-[0] items-center gap-2">
        <span className="flex flex-none text-text-2">{icon}</span>
        <span className="type-body-strong min-w-[0] flex-1 truncate">
          {recordName} was not changed
        </span>
        {time ? <RowTime className="flex-none">{time}</RowTime> : null}
      </div>
      <span className="type-label text-text-2">{sentence}</span>
      {values}
      <div className="flex flex-wrap gap-2">{buttons}</div>
    </>
  );
  const shared = "flex min-w-[0] flex-col gap-3 p-4";
  if (plain) {
    return (
      <div
        className={cx(
          shared,
          "rounded-lg border border-line border-solid bg-control",
          className,
        )}
        {...rest}
      >
        {body}
      </div>
    );
  }
  return (
    <Glass className={cx(shared, className)} {...rest}>
      {body}
    </Glass>
  );
}

function Value({ word, children }: { word: string; children: ReactNode }) {
  return (
    <div className="flex min-w-[0] flex-col gap-[2px] rounded-md bg-control px-3 py-2">
      <span className="type-caption tracking-[.04em] text-text-2 uppercase">
        {word}
      </span>
      <span className="type-body-strong break-words text-text">{children}</span>
    </div>
  );
}
