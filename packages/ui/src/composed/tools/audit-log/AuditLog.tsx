import {
  ArrowCounterClockwise,
  ArrowRight,
  CaretDown,
  Info,
} from "@heem/assets/icons";
import type { HTMLAttributes } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Button } from "../../../core/button/Button";
import { ChoiceChip } from "../../../core/chip/Chip";
import { Icon } from "../../../core/icon/Icon";
import { EmptyLine, Label } from "../../../core/label/Label";
import { Link } from "../../../core/link/Link";
import { Row } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Surface } from "../../../core/surface/Surface";
import { canUndo, hasFilter } from "./audit-log";

/** Who made a change: an avatar in their accent. */
export type AuditPerson = {
  name: string;
  /** The letter in the avatar. */
  initial: string;
  /** The person's accent class, such as `accent-tide`. */
  accentClass: string;
};

export type AuditEntryKind =
  /** An ordinary change. */
  | "change"
  /** The new entry that undid a change ("Alex undid: ..."). */
  | "undo"
  /** The original of a change that was undone: dimmed, marked Undone. */
  | "undone";

export type AuditEntryProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title" | "onClick"
> & {
  person: AuditPerson;
  /** The change in plain words, such as "Wake word of Kitchen tablet". */
  what: string;
  /** The old value, struck through. */
  from: string;
  /** The new value. */
  to: string;
  /** Who and when, such as "Alex · 09:20". */
  when: string;
  kind?: AuditEntryKind;
  /** Where the change cannot be undone: the reason stands in place of Undo. */
  reason?: string;
  /** Undo was pressed and home has not answered yet. */
  undoing?: boolean;
  onUndo?: () => void;
  /** Opens the entry. Makes the row touchable. */
  onOpen?: () => void;
  /** A narrow screen: the end goes under the lines. */
  narrow?: boolean;
};

// The end of an entry sits at the right of the lines, or under them on a narrow screen.
const endWide = "[&>:last-child]:gap-3";
const endNarrow =
  "[&>:last-child]:flex-[1_0_100%] [&>:last-child]:justify-between [&>:last-child]:gap-3 [&>:last-child]:pl-[calc(var(--s-8)+var(--s-3))]";

/**
 * One change: who, what, from which value to which, when, and at its end Undo,
 * the reason it cannot be undone, or the word Undone.
 */
export function AuditEntry({
  person,
  what,
  from,
  to,
  when,
  kind = "change",
  reason,
  undoing,
  onUndo,
  onOpen,
  narrow,
  className,
  ...rest
}: AuditEntryProps) {
  const undone = kind === "undone";
  const lock = reason;
  const withoutAction = !canUndo(kind);
  return (
    <Row
      {...rest}
      onClick={onOpen}
      leading={
        <Avatar size={32} className={person.accentClass} name={person.name}>
          {person.initial}
        </Avatar>
      }
      title={what}
      description={
        <span className="type-label flex min-w-[0] items-center gap-2">
          <span className="min-w-[0] overflow-hidden text-ellipsis whitespace-nowrap text-text-3 [text-decoration:line-through]">
            {from}
          </span>
          <Icon
            icon={ArrowRight}
            small
            className="text-text-3 rtl:-scale-x-100"
          />
          <span className="min-w-[0] overflow-hidden text-ellipsis whitespace-nowrap [font-weight:600] text-text">
            {to}
          </span>
        </span>
      }
      end={
        <>
          <span
            className={cx(
              "type-caption whitespace-nowrap tracking-[0]! text-text-2",
              undone && "opacity-[.55]",
            )}
          >
            {when}
          </span>
          {undone ? (
            <span className="type-label inline-flex items-center gap-1 whitespace-nowrap text-text-2">
              <Icon icon={ArrowCounterClockwise} small /> Undone
            </span>
          ) : lock ? (
            <span
              className={cx(
                "type-caption flex items-center gap-1 tracking-[0]! text-text-2",
                narrow ? "flex-1" : "w-[calc(var(--s-16)*3)] flex-none",
              )}
            >
              <Icon icon={Info} small />
              <span>{lock}</span>
            </span>
          ) : withoutAction ? null : undoing ? (
            <Button
              kind="quiet"
              size="small"
              aria-disabled="true"
              className="pointer-events-none text-text-2!"
              icon={
                <span
                  aria-hidden="true"
                  className="size-[calc(var(--icon-sm)+4px)] flex-none animate-spin rounded-full border-2 border-[color-mix(in_srgb,var(--text)_25%,transparent)] border-solid border-t-text [animation-duration:800ms]"
                />
              }
            >
              Undoing
            </Button>
          ) : (
            <Button
              kind="quiet"
              size="small"
              icon={<ArrowCounterClockwise />}
              onClick={onUndo}
            >
              Undo
            </Button>
          )}
        </>
      }
      className={cx(
        "px-3! [&>*:first-child>span:last-child]:gap-[2px]",
        narrow ? "flex-wrap items-start gap-y-1" : "",
        narrow ? endNarrow : endWide,
        undone && "[&>:first-child]:opacity-[.55]",
        className,
      )}
    />
  );
}

export type AuditFilter = {
  /** What the chip is called while nothing is set: "Person", "Any time". */
  name: string;
  /** What is set, shown in place of the name. */
  value?: string;
};

export type AuditDay = {
  /** "Today", "Yesterday", or the date. */
  label: string;
  entries: (AuditEntryProps & { id: string })[];
};

export type AuditFiltersProps = {
  filters: AuditFilter[];
  onFilterOpen?: (name: string) => void;
  onClearFilters?: () => void;
  /** A narrow screen: the chips slide sideways in one row. */
  narrow?: boolean;
  className?: string;
};

/** The pick chips above the list, with Clear while one is set. */
export function AuditFilters({
  filters,
  onFilterOpen,
  onClearFilters,
  narrow,
  className,
}: AuditFiltersProps) {
  return (
    <div
      className={cx(
        "flex items-center gap-2 pb-1",
        narrow
          ? "-mx-4 flex-nowrap overflow-x-auto px-4 pt-[0] [scrollbar-width:none] [&>*]:flex-none"
          : "flex-wrap",
        className,
      )}
    >
      {filters.map((filter) => (
        <ChoiceChip
          key={filter.name}
          chosen={filter.value !== undefined}
          onClick={() => onFilterOpen?.(filter.name)}
        >
          {filter.value ?? filter.name}
          <CaretDown className="text-text-2" />
        </ChoiceChip>
      ))}
      {hasFilter(filters) ? (
        <Link className="ml-1" onClick={onClearFilters}>
          Clear
        </Link>
      ) : null}
    </div>
  );
}

/** The sentence when there is nothing to list. */
export function AuditEmpty({ className }: { className?: string }) {
  return (
    <Surface className={cx("w-full p-3", className)}>
      <EmptyLine className="px-1! py-3!">No changes yet.</EmptyLine>
    </Surface>
  );
}

/** The sentence when the filters match nothing, with Clear beside it. */
export function AuditNoMatch({
  onClearFilters,
  className,
}: {
  onClearFilters?: () => void;
  className?: string;
}) {
  return (
    <Surface className={cx("w-full p-3", className)}>
      <div className="flex flex-wrap items-center gap-3 px-1 py-3">
        <EmptyLine className="p-[0]!">
          No changes match these filters.
        </EmptyLine>
        <Link onClick={onClearFilters}>Clear</Link>
      </div>
    </Surface>
  );
}

export type AuditLogProps = {
  filters: AuditFilter[];
  /** Newest first, one group for each day. */
  days: AuditDay[];
  onFilterOpen?: (name: string) => void;
  onClearFilters?: () => void;
  /** A narrow screen. */
  narrow?: boolean;
  className?: string;
};

/**
 * The list of every change, under its filter chips, a label for each day.
 * One wide column, at most twelve times s-16 wide.
 */
export function AuditLog({
  filters,
  days,
  onFilterOpen,
  onClearFilters,
  narrow,
  className,
}: AuditLogProps) {
  return (
    <div
      className={cx(
        "flex w-full max-w-[calc(var(--s-16)*12)] min-w-[0] flex-col gap-2",
        className,
      )}
    >
      <AuditFilters
        filters={filters}
        onFilterOpen={onFilterOpen}
        onClearFilters={onClearFilters}
        narrow={narrow}
      />
      {days.length === 0 ? (
        hasFilter(filters) ? (
          <AuditNoMatch onClearFilters={onClearFilters} />
        ) : (
          <AuditEmpty />
        )
      ) : (
        days.map((day) => (
          <section key={day.label} className="flex min-w-[0] flex-col gap-1">
            <Label kind="day" className="pt-2 pl-1!">
              {day.label}
            </Label>
            <div className="flex flex-col gap-[2px] [&>*]:rounded-md">
              {day.entries.map(({ id, ...entry }) => (
                <AuditEntry key={id} narrow={narrow} {...entry} />
              ))}
            </div>
          </section>
        ))
      )}
    </div>
  );
}
