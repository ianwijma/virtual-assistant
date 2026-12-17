import {
  ArrowUp,
  ListChecks,
  Lock,
  PencilSimple,
  PushPin,
  Trash,
  UsersThree,
} from "@heem/assets/icons";
import type { HouseholdList } from "@heem/bridge";
import { Icon, MenuItem, MenuPopup, MenuSeparator, Scrim } from "@heem/ui";
import { type ReactNode, useMemo, useRef } from "react";

/**
 * Which items a menu holds. A held row (board L6) has Rename, Pin list, Send
 * to a device, Make private and Delete. An open entry (board L9) has Rename,
 * Turn into a note, Pin list and Make private. `full` has all of them, for a
 * wide screen where no row can be held.
 */
export type ListMenuKind = "row" | "entry" | "full";

export type ListMenuItemsProps = {
  list: HouseholdList;
  kind: ListMenuKind;
  /** Whether the page reaches home: Send to a device is dimmed without it. */
  connected: boolean;
  onRename: () => void;
  onTurnInto: () => void;
  onPin: () => void;
  onMakePrivate: () => void;
  onShare: () => void;
  onSend: () => void;
  onDelete: () => void;
};

const icon = (glyph: Parameters<typeof Icon>[0]["icon"]) => (
  <Icon icon={glyph} small />
);

/** The items of a list's menu. Put them inside a `Menu` or `MenuButton`. */
export function ListMenuItems({
  list,
  kind,
  connected,
  onRename,
  onTurnInto,
  onPin,
  onMakePrivate,
  onShare,
  onSend,
  onDelete,
}: ListMenuItemsProps) {
  const isPrivate = list.owner !== undefined;
  const withTurnInto = kind !== "row";
  const withSend = kind !== "entry";
  const withDelete = kind !== "entry";
  return (
    <>
      <MenuItem icon={icon(PencilSimple)} onSelect={onRename}>
        Rename
      </MenuItem>
      {withTurnInto ? (
        <MenuItem
          icon={icon(list.list_kind === "note" ? ListChecks : PencilSimple)}
          onSelect={onTurnInto}
        >
          {list.list_kind === "note"
            ? "Turn into a checklist"
            : "Turn into a note"}
        </MenuItem>
      ) : null}
      <MenuItem icon={icon(PushPin)} onSelect={onPin}>
        Pin list
      </MenuItem>
      {withSend ? (
        <MenuItem
          icon={icon(ArrowUp)}
          disabled={!connected}
          title={connected ? undefined : "Home cannot be reached"}
          onSelect={onSend}
        >
          Send to a device
        </MenuItem>
      ) : null}
      {isPrivate ? (
        <MenuItem icon={icon(UsersThree)} onSelect={onShare}>
          Share with the household
        </MenuItem>
      ) : list.may_make_private ? (
        <MenuItem icon={icon(Lock)} onSelect={onMakePrivate}>
          Make private
        </MenuItem>
      ) : null}
      {withDelete ? (
        <>
          <MenuSeparator />
          <MenuItem danger icon={icon(Trash)} onSelect={onDelete}>
            Delete
          </MenuItem>
        </>
      ) : null}
    </>
  );
}

export type AnchoredMenuProps = {
  /** The element the menu hangs under (a row or a line); none keeps it closed. */
  anchor: HTMLElement | null;
  /** The positioned element the menu is placed in. */
  container: HTMLElement | null;
  label: string;
  onClose: () => void;
  children: ReactNode;
};

/**
 * A menu under a row that was held. The row lives in a described screen, so
 * the menu is placed from the row's box, inside the `relative` element that
 * holds the screen.
 */
export function AnchoredMenu({
  anchor,
  container,
  label,
  onClose,
  children,
}: AnchoredMenuProps) {
  const anchorRef = useRef<HTMLElement | null>(null);
  anchorRef.current = anchor;
  const place = useMemo(() => {
    if (!anchor || !container) return undefined;
    const row = anchor.getBoundingClientRect();
    const room = container.getBoundingClientRect();
    return {
      top: row.bottom - room.top,
      left: row.left - room.left,
      width: row.width,
      height: row.height,
    };
  }, [anchor, container]);
  const open = anchor !== null && place !== undefined;
  // The dimmed layer has a hole where the held row is, so the row stays sharp
  // (board L6).
  const hole = place
    ? `polygon(evenodd, 0 0, 100% 0, 100% 100%, 0 100%, 0 0, ${place.left}px ${place.top - place.height}px, ${place.left}px ${place.top}px, ${place.left + place.width}px ${place.top}px, ${place.left + place.width}px ${place.top - place.height}px, ${place.left}px ${place.top - place.height}px)`
    : undefined;
  return (
    <>
      {/* The page behind the menu is dimmed (board L6). The menu closes on
          a touch outside it, so the layer takes none. */}
      {open ? (
        <Scrim
          aria-hidden="true"
          className="pointer-events-none absolute inset-[0px] z-40 [backdrop-filter:blur(calc(var(--s-1)*.75))]"
          style={{ clipPath: hole }}
        />
      ) : null}
      <MenuPopup
        open={open}
        anchorRef={anchorRef}
        label={label}
        onClose={onClose}
        autoFocus="list"
        style={
          place && { top: place.top, left: place.left, width: place.width }
        }
      >
        {children}
      </MenuPopup>
    </>
  );
}
