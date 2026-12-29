import {
  MagnifyingGlass,
  PencilSimple,
  type Icon as PhosphorIcon,
} from "@heem/assets/icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Badged, Count } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { Divider, Label } from "../../../core/label/Label";
import { List, Row } from "../../../core/row/Row";
import { Search } from "../../../core/search/Search";
import { cx } from "../../../core/shared/hooks";
import { Glass, Surface } from "../../../core/surface/Surface";
import { type HeemVersions, VersionLine } from "../version-line/VersionLine";

/** A pointer or key state, drawn as a still for the stories. */
export type SideBarState = "hover" | "pressed" | "focus";

/** One destination or area: an icon and a word, and a count if something waits. */
export type SideBarEntry = {
  id: string;
  label: string;
  icon: PhosphorIcon;
  /** How many things wait there. In a rail it rides on the icon's corner. */
  count?: number;
  /** Draws a pointer or key state as a still, for the stories. */
  state?: SideBarState;
};

/** Entries under one label. */
export type SideBarGroup = {
  id: string;
  /** The label over the group. The rail has none. */
  label?: string;
  entries: SideBarEntry[];
  /** The small pencil at the end of the label, such as "Change the four". */
  editLabel?: string;
  onEdit?: () => void;
  /**
   * Changing the group: the pencil is Done, each entry shows its number (1 to
   * 4), a touch on one chooses its slot, and a touch on an entry of another
   * group (`onSelect`) puts that area in the chosen slot.
   */
  editing?: boolean;
  /** The word of the button that ends changing. */
  doneLabel?: string;
  onDone?: () => void;
  /** The slot to be replaced, by the number drawn in it. */
  chosenSlot?: number;
  onChooseSlot?: (slot: number) => void;
  /** The thin line under the group, such as under the pinned four. */
  lineAfter?: boolean;
};

export type SideBarAccent =
  | "tide"
  | "ember"
  | "aurora"
  | "moss"
  | "blossom"
  | "cherry"
  | "graphite";

const accentClasses: Record<SideBarAccent, string> = {
  tide: "accent-tide",
  ember: "accent-ember",
  aurora: "accent-aurora",
  moss: "accent-moss",
  blossom: "accent-blossom",
  cherry: "accent-cherry",
  graphite: "accent-graphite",
};

/** The signed-in person at the foot. */
export type SideBarPerson = {
  name: string;
  /** The letter in the avatar. */
  initial: string;
  /** The person's photo, shown in place of the letter. */
  photo?: string;
  /** The line under the name. Only the admin panel shows it. */
  role?: string;
  accent: SideBarAccent;
  state?: SideBarState;
};

export type SideBarProps = {
  groups: SideBarGroup[];
  selectedId?: string;
  onSelect?: (entryId: string) => void;
  /** A rail of icons, for the medium width with the third level open. */
  rail?: boolean;
  /** A plain surface in place of glass. */
  plain?: boolean;
  searchPlaceholder?: string;
  searchValue?: string;
  onSearchChange?: (value: string) => void;
  /** In the rail: the search icon was touched. */
  onSearchOpen?: () => void;
  /** Stands above the person and stays while the groups scroll, such as the folded call. */
  abovePerson?: ReactNode;
  person?: SideBarPerson;
  /** The name of the person's button for a screen reader. */
  personLabel?: string;
  /** The person was touched: opens the account menu. */
  onPerson?: () => void;
  /** The version, below everything else. */
  version?: HeemVersions;
  className?: string;
};

// The width of the column and of the rail, set once as local variables.
const widths =
  "[--side-w:calc(var(--s-16)*4-var(--s-4))] [--rail-w:calc(var(--s-12)+var(--s-4))] " +
  "in-[.compact]:[--side-w:calc(var(--s-16)*3+var(--s-6))] in-[.compact]:[--rail-w:calc(var(--s-12)+var(--s-2))]";

// The chosen item: a soft accent ground, a little deeper on hover. On glass it is laid over the solid glass.
const chosen =
  "in-[[data-glass]]:[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--glass-solid)]! " +
  "hover:bg-[color-mix(in_srgb,var(--accent)_22%,transparent)] " +
  "in-[[data-glass]]:hover:[background:linear-gradient(color-mix(in_srgb,var(--accent)_22%,transparent),color-mix(in_srgb,var(--accent)_22%,transparent)),var(--glass-solid)]!";

const pressedGround =
  "active:bg-[color-mix(in_srgb,var(--text)_16%,transparent)]";

/** A name shown beside a rail icon, drawn by the bar outside the scrolling groups. */
type RailTip = { label: string; top: number; left: number };

/** The rail item a name belongs to: the bar places the name beside it. */
type RailTipAnchor = { label: string; element: HTMLElement };

// Where the name of a rail item goes, in the bar's own box.
function placeTip({ label, element }: RailTipAnchor): RailTip | null {
  const ground = element.closest<HTMLElement>("[data-side-ground]");
  if (!ground) return null;
  const item = element.getBoundingClientRect();
  const frame = ground.getBoundingClientRect();
  return {
    label,
    top: item.top + item.height / 2 - frame.top - ground.clientTop,
    left: item.right - frame.left - ground.clientLeft,
  };
}

function SideBarItem({
  entry,
  selected,
  rail,
  slot,
  onSelect,
  onTip,
}: {
  entry: SideBarEntry;
  selected: boolean;
  rail?: boolean;
  /** Changing the pinned group: the number drawn in the item, in place of a count. */
  slot?: number;
  onSelect?: (entryId: string) => void;
  /**
   * Given while the rail scrolls: its scrollport would cut the name off, so the
   * bar draws the name outside and this item only says when to show or hide it.
   */
  onTip?: (anchor: RailTipAnchor | null) => void;
}) {
  const showTip = (element: HTMLElement) => {
    onTip?.({ label: entry.label, element });
  };
  const icon = (
    <span className={cx("flex", selected ? "text-accent-text" : "text-text-2")}>
      <Icon icon={entry.icon} />
    </span>
  );
  const count =
    slot !== undefined ? (
      <Count value={slot} neutral={!selected} />
    ) : entry.count === undefined ? null : (
      <Count value={entry.count} />
    );
  const tipShown = entry.state === "hover" || entry.state === "focus";
  return (
    <div className="group relative">
      <Row
        onMouseEnter={
          onTip ? (event) => showTip(event.currentTarget) : undefined
        }
        onMouseLeave={onTip ? () => onTip(null) : undefined}
        onFocus={
          onTip
            ? (event) => {
                if ((event.target as Element).matches(":focus-visible")) {
                  showTip(event.currentTarget);
                }
              }
            : undefined
        }
        onBlur={onTip ? () => onTip(null) : undefined}
        selected={selected}
        onClick={() => onSelect?.(entry.id)}
        aria-label={
          slot !== undefined
            ? `Slot ${slot}, ${entry.label}`
            : rail
              ? entry.label
              : undefined
        }
        aria-pressed={slot !== undefined ? selected : undefined}
        data-state={entry.state}
        leading={
          rail && count ? (
            <Badged count badge={count}>
              {icon}
            </Badged>
          ) : (
            icon
          )
        }
        title={
          <span
            className={cx(
              "type-label [font-weight:500]!",
              selected && "[font-weight:600]! text-accent-text",
            )}
          >
            {entry.label}
          </span>
        }
        end={rail ? undefined : count}
        className={cx(
          "min-h-control! rounded-md! py-[0px]!",
          "data-[state=hover]:bg-control-hover data-[state=pressed]:bg-[color-mix(in_srgb,var(--text)_16%,transparent)]",
          "data-[state=focus]:[&>button]:after:rounded-md data-[state=focus]:[&>button]:after:outline-accent",
          rail
            ? "w-control! px-[0px]! [&>button>span:last-child]:hidden [&>button]:justify-center"
            : "px-3!",
          selected && chosen,
        )}
      />
      {rail && !onTip ? (
        <span
          aria-hidden="true"
          className={cx(
            "pointer-events-none absolute top-1/2 left-[calc(100%+var(--s-2))] z-20 -translate-y-1/2",
            "whitespace-nowrap rounded-xs border border-solid border-line bg-glass-solid px-2 py-1",
            "type-label [font-weight:600]! text-text shadow-card",
            "transition-opacity duration-fast ease-standard",
            tipShown
              ? "opacity-100"
              : "opacity-0 group-hover:opacity-100 group-has-[:focus-visible]:opacity-100",
          )}
        >
          {entry.label}
        </span>
      ) : null}
    </div>
  );
}

function SideBarPersonButton({
  person,
  rail,
  label,
  onPerson,
}: {
  person: SideBarPerson;
  rail?: boolean;
  label: string;
  onPerson?: () => void;
}) {
  const avatar = (
    <Avatar
      size={32}
      photo={person.photo}
      className={accentClasses[person.accent]}
    >
      {person.initial}
    </Avatar>
  );
  return (
    <div
      className={cx(
        "flex-none self-stretch border-line border-t border-solid pt-2",
        rail && "flex justify-center",
      )}
    >
      <button
        type="button"
        aria-label={rail ? `${person.name}, ${label}` : label}
        data-state={person.state}
        onClick={onPerson}
        className={cx(
          "flex cursor-pointer items-center rounded-sm text-left text-text",
          "hover:bg-control-hover",
          pressedGround,
          "outline-solid outline-transparent outline-focus focus-visible:outline-accent",
          "outline-offset-[calc(var(--focus-ring)*-1)]",
          rail ? "w-auto p-1" : "w-full px-2 py-1",
        )}
      >
        {rail ? (
          avatar
        ) : (
          <span className="flex min-w-[0] flex-1 items-center gap-3">
            {avatar}
            <span className="flex min-w-[0] flex-col overflow-hidden">
              <span className="type-label overflow-hidden text-ellipsis whitespace-nowrap [font-weight:600]">
                {person.name}
              </span>
              {person.role ? (
                <span className="type-caption text-text-2 [font-weight:500]">
                  {person.role}
                </span>
              ) : null}
            </span>
          </span>
        )}
      </button>
    </div>
  );
}

/**
 * The first column of a medium or wide screen: a search field, the groups of
 * destinations or areas, and the person who is signed in. Glass, or plain
 * with `plain`; a rail of icons with `rail`. Give it the height of its place.
 */
export function SideBar({
  groups,
  selectedId,
  onSelect,
  rail,
  plain,
  searchPlaceholder = "Search",
  searchValue,
  onSearchChange,
  onSearchOpen,
  abovePerson,
  person,
  personLabel = "Account menu",
  onPerson,
  version,
  className,
}: SideBarProps) {
  const Ground = plain ? Surface : Glass;
  const body = useRef<HTMLDivElement>(null);
  const searchBox = useRef<HTMLDivElement>(null);
  const searchAsked = useRef(false);
  const content = useRef<HTMLDivElement>(null);
  const [overflowing, setOverflowing] = useState(false);
  const [tip, setTip] = useState<RailTip | null>(null);
  const tipAnchor = useRef<RailTipAnchor | null>(null);
  const showTip = (anchor: RailTipAnchor | null) => {
    tipAnchor.current = anchor;
    setTip(anchor ? placeTip(anchor) : null);
  };
  // On a scroll the name follows the item that has keyboard focus while that
  // item is in view (Tab scrolls a cut-off item in); a name shown on hover goes.
  const onGroupsScroll = () => {
    const anchor = tipAnchor.current;
    const element = body.current;
    if (
      !anchor ||
      !element ||
      !anchor.element.contains(document.activeElement)
    ) {
      showTip(null);
      return;
    }
    const item = anchor.element.getBoundingClientRect();
    const room = element.getBoundingClientRect();
    const middle = item.top + item.height / 2;
    // Out of view the name hides, and comes back when the item scrolls back in.
    setTip(
      middle >= room.top && middle <= room.bottom ? placeTip(anchor) : null,
    );
  };

  // The groups scroll when they are taller than the room; search and person
  // stay. The groups' own box is watched, so added or removed entries count.
  useEffect(() => {
    const element = body.current;
    const inner = content.current;
    if (!element || !inner || typeof ResizeObserver === "undefined") return;
    const measure = () => {
      setOverflowing(element.scrollHeight > element.clientHeight + 1);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    observer.observe(inner);
    return () => observer.disconnect();
  }, []);

  // A name that was shown goes when the rail stops scrolling or leaves.
  useEffect(() => {
    if (rail && overflowing) return;
    tipAnchor.current = null;
    setTip(null);
  }, [rail, overflowing]);

  // Search in the rail opens the full bar: the field that replaces it takes focus.
  useEffect(() => {
    if (rail || !searchAsked.current) return;
    searchAsked.current = false;
    searchBox.current?.querySelector("input")?.focus({ preventScroll: true });
  }, [rail]);

  return (
    <Ground
      data-side-ground=""
      className={cx(
        "relative flex min-w-[0] flex-none flex-col gap-2 p-2",
        widths,
        rail ? "w-(--rail-w) items-center px-1" : "w-(--side-w)",
        className,
      )}
    >
      <div
        ref={searchBox}
        className={cx("flex-none", rail && "flex self-stretch justify-center")}
      >
        {rail ? (
          <Button
            kind="quiet"
            iconOnly
            aria-label={searchPlaceholder}
            title={searchPlaceholder}
            icon={<Icon icon={MagnifyingGlass} />}
            onClick={() => {
              searchAsked.current = true;
              onSearchOpen?.();
            }}
          />
        ) : (
          <Search
            placeholder={searchPlaceholder}
            value={searchValue}
            onValueChange={onSearchChange}
          />
        )}
      </div>
      <div
        ref={body}
        onScroll={onGroupsScroll}
        className={cx(
          "flex min-h-[0] flex-1 flex-col gap-1 [scrollbar-width:none]",
          // The rail lets its tips reach out past it, until its icons need to scroll.
          rail && !overflowing ? "overflow-visible" : "overflow-y-auto",
          rail && "items-center",
        )}
      >
        <div
          ref={content}
          className={cx(
            "flex flex-none flex-col gap-1",
            rail && "items-center",
          )}
        >
          {groups.map((group, place) => {
            const line = rail ? place < groups.length - 1 : group.lineAfter;
            return (
              <div key={group.id} className="contents">
                <div className={cx("flex flex-col", rail && "items-center")}>
                  {rail || !group.label ? null : group.onEdit ? (
                    <div className="flex items-center">
                      <Label className="min-w-[0] flex-1">{group.label}</Label>
                      {group.editing ? (
                        <Button
                          kind="quiet"
                          size="small"
                          className="mr-1 flex-none"
                          onClick={group.onDone}
                        >
                          {group.doneLabel ?? "Done"}
                        </Button>
                      ) : (
                        <Button
                          kind="quiet"
                          size="small"
                          iconOnly
                          className="mr-1 flex-none"
                          aria-label={group.editLabel ?? "Change"}
                          title={group.editLabel}
                          icon={<Icon icon={PencilSimple} small />}
                          onClick={group.onEdit}
                        />
                      )}
                    </div>
                  ) : (
                    <Label className="pt-3!">{group.label}</Label>
                  )}
                  <List
                    kind="inset"
                    className={cx("p-[0px]!", rail && "items-center")}
                  >
                    {group.entries.map((entry, index) => {
                      const slot = group.editing ? index + 1 : undefined;
                      return (
                        <SideBarItem
                          key={entry.id}
                          entry={entry}
                          selected={
                            slot !== undefined
                              ? slot === group.chosenSlot
                              : entry.id === selectedId
                          }
                          rail={rail}
                          slot={slot}
                          onSelect={
                            slot !== undefined
                              ? () => group.onChooseSlot?.(slot)
                              : onSelect
                          }
                          onTip={rail && overflowing ? showTip : undefined}
                        />
                      );
                    })}
                  </List>
                </div>
                {line ? (
                  <Divider
                    className={cx(
                      "my-1! flex-none self-stretch",
                      rail ? "mx-2!" : "mx-3!",
                    )}
                  />
                ) : null}
              </div>
            );
          })}
        </div>
      </div>
      {tip ? (
        <span
          aria-hidden="true"
          style={{ top: tip.top, left: tip.left }}
          className={cx(
            "pointer-events-none absolute z-20 ml-2 -translate-y-1/2",
            "whitespace-nowrap rounded-xs border border-solid border-line bg-glass-solid px-2 py-1",
            "type-label [font-weight:600]! text-text shadow-card",
          )}
        >
          {tip.label}
        </span>
      ) : null}
      {abovePerson ? (
        <div className="flex-none self-stretch">{abovePerson}</div>
      ) : null}
      {person ? (
        <SideBarPersonButton
          person={person}
          rail={rail}
          label={personLabel}
          onPerson={onPerson}
        />
      ) : null}
      {version ? (
        <VersionLine {...version} form={rail ? "rail" : undefined} />
      ) : null}
    </Ground>
  );
}
