import {
  ArrowUp,
  ListChecks,
  Lock,
  PencilSimple,
  PushPin,
  Trash,
  UsersThree,
  X,
} from "@heem/assets/icons";
import type { HouseholdList } from "@heem/bridge";
import { Icon, MenuItem, MenuPopup, MenuSeparator, Scrim } from "@heem/ui";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/**
 * Which items a menu holds. A held row (board L6) has Rename, Pin list, Send
 * to a device, Make private and Delete. An open entry (board L9) has Rename,
 * Turn into a note, Pin list and Make private. `full` has all of them, for a
 * wide screen where no row can be held.
 */
export type ListMenuKind = "row" | "entry" | "full";

/** The menu of a held line: Edit and Delete. */
export function ItemMenuItems({
  onEdit,
  onDelete,
}: {
  onEdit: () => void;
  onDelete: () => void;
}) {
  return (
    <>
      <MenuItem onSelect={onEdit}>Edit</MenuItem>
      <MenuItem danger onSelect={onDelete}>
        Delete
      </MenuItem>
    </>
  );
}

export type ListMenuItemsProps = {
  list: HouseholdList;
  kind: ListMenuKind;
  /** Whether the page reaches home: Send to a device is dimmed without it. */
  connected: boolean;
  onRename: () => void;
  onTurnInto: () => void;
  /** Left out: no Pin list item (a device whose four are not changed on it). */
  onPin?: () => void;
  onMakePrivate: () => void;
  /** Opens the sheet that says who has the private list. */
  onShare: () => void;
  /** Takes a list that somebody else shares off the person's own lists. */
  onLeave: () => void;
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
  onLeave,
  onSend,
  onDelete,
}: ListMenuItemsProps) {
  // Somebody else's list keeps its name, its kind and who has it.
  if (list.shared_by_owner) {
    return (
      <>
        {onPin ? (
          <>
            <MenuItem icon={icon(PushPin)} onSelect={onPin}>
              Pin list
            </MenuItem>
            <MenuSeparator />
          </>
        ) : null}
        <MenuItem
          danger
          icon={icon(X)}
          disabled={!connected}
          title={connected ? undefined : "Home cannot be reached"}
          onSelect={onLeave}
        >
          Remove from my lists
        </MenuItem>
      </>
    );
  }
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
      {onPin ? (
        <MenuItem icon={icon(PushPin)} onSelect={onPin}>
          Pin list
        </MenuItem>
      ) : null}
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
          Share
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
  /** Finds the element the menu hangs under (a row or a line); none keeps it closed. */
  find: (() => HTMLElement | null) | null;
  label: string;
  onClose: () => void;
  children: ReactNode;
};

type HeldBox = {
  top: number;
  left: number;
  width: number;
  height: number;
  radius: string;
};

/**
 * A menu under a row that was held (board L6). A layer fixed over the whole
 * window, bars included, dims and blurs everything. A sharp copy of the held
 * row sits above it, in the row's own place, and the menu hangs under that
 * copy. The layer is a child of the document body, so no container of the
 * page (a transform, an overflow, a scroll) can move or clip it.
 */
export function AnchoredMenu({
  find,
  label,
  onClose,
  children,
}: AnchoredMenuProps) {
  const holder = useRef<HTMLDivElement>(null);
  const copy = useRef<HTMLDivElement>(null);
  const [shown, setShown] = useState<
    { row: HTMLElement; box: HeldBox } | undefined
  >();
  const findRef = useRef(find);
  findRef.current = find;
  const active = find !== null;

  // The described screen draws its rows again after a hold, so the element
  // that was held can be gone. Look the row up again each time, and follow it.
  useLayoutEffect(() => {
    if (!active) {
      setShown(undefined);
      return;
    }
    const measure = () => {
      const row = findRef.current?.() ?? null;
      if (!row?.isConnected) return;
      const rect = row.getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) return;
      setShown((now) =>
        now &&
        now.row === row &&
        now.box.top === rect.top &&
        now.box.left === rect.left &&
        now.box.width === rect.width &&
        now.box.height === rect.height
          ? now
          : {
              row,
              box: {
                top: rect.top,
                left: rect.left,
                width: rect.width,
                height: rect.height,
                radius: getComputedStyle(row).borderTopLeftRadius,
              },
            },
      );
    };
    measure();
    const frame = requestAnimationFrame(measure);
    const poll = setInterval(measure, 250);
    window.addEventListener("resize", measure);
    return () => {
      cancelAnimationFrame(frame);
      clearInterval(poll);
      window.removeEventListener("resize", measure);
    };
  }, [active]);

  // The copy is the row itself, cloned: it keeps its own look and is sharp.
  useLayoutEffect(() => {
    const target = copy.current;
    if (!target || !shown) return;
    const clone = shown.row.cloneNode(true) as HTMLElement;
    clone.style.width = "100%";
    clone.style.height = "100%";
    clone.style.margin = "0";
    clone.style.pointerEvents = "none";
    target.replaceChildren(clone);
  }, [shown]);

  if (!active || !shown) return null;
  const box = shown.box;
  return createPortal(
    // The layer takes no touch: the menu closes on one outside it.
    <div className="pointer-events-none fixed inset-[0px] z-[100]">
      <Scrim
        aria-hidden="true"
        className="absolute inset-[0px] [backdrop-filter:blur(calc(var(--s-1)*.75))]"
      />
      <div
        ref={holder}
        className="absolute"
        style={{
          top: box.top,
          left: box.left,
          width: box.width,
          height: box.height,
        }}
      >
        <div
          ref={copy}
          aria-hidden="true"
          className="size-full overflow-hidden"
          style={{
            borderRadius: box.radius,
            background: "color-mix(in srgb, var(--bg) 80%, transparent)",
          }}
        />
        <MenuPopup
          open
          anchorRef={holder}
          label={label}
          onClose={onClose}
          autoFocus="list"
          className="pointer-events-auto w-full"
        >
          {children}
        </MenuPopup>
      </div>
    </div>,
    document.body,
  );
}
