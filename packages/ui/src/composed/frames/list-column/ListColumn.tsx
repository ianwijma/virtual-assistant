import { type Icon as PhosphorIcon, Lock, Plus } from "@heem/assets/icons";
import type { ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { EmptyLine, Label, Path } from "../../../core/label/Label";
import { List, Row } from "../../../core/row/Row";
import { Highlight } from "../../../core/search/Search";
import { cx } from "../../../core/shared/hooks";
import { Surface } from "../../../core/surface/Surface";
import {
  WaitingCount,
  WaitingToSendMark,
} from "../../conversation/quiet-states/QuietStates";

/** A pointer or key state, drawn as a still for the stories. */
export type ListColumnState = "hover" | "pressed" | "focus";

/** One item of the list. */
export type ListColumnItem = {
  id: string;
  title: string;
  /** The second line. A status word leads it: "Online · Household tablet". */
  description?: string;
  /** A change waits to be sent: the mark takes the second line. */
  waiting?: boolean;
  /** The leading part: an `IconBox` or an `Avatar`, or nothing. */
  lead?: ReactNode;
  /** The end: a status `Dot`, a `Chip` or a `Count`. */
  end?: ReactNode;
  /** Only an admin may change it: a small lock at the end. It still opens. */
  locked?: boolean;
  /** Draws a pointer or key state as a still, for the stories. */
  state?: ListColumnState;
  /** Also drawn as the chosen one, for the still of a chosen row that is pointed at. */
  chosen?: boolean;
};

/** Items under one label. */
export type ListColumnGroup = {
  id: string;
  /** The label in the core style. The first group has none when it is the only one. */
  label?: string;
  /** What needs a decision: a warning dot leads the label. */
  waiting?: boolean;
  items: ListColumnItem[];
};

export type ListColumnProps = {
  /** The heading, in heading type. */
  title: string;
  /** How many changes wait to be sent: their count sits beside the title. */
  waitingCount?: number;
  /** The groups, the group waiting for approval first. */
  groups: ListColumnGroup[];
  selectedId?: string;
  onSelect?: (itemId: string) => void;
  /** The add button at the foot, such as "Add a device". */
  addLabel?: string;
  onAdd?: () => void;
  /** One sentence shown when no group holds an item. */
  emptyLine?: string;
  className?: string;
};

const columnWidths =
  "[--lcol-w:calc(var(--s-16)*4+var(--s-4))] in-[.compact]:[--lcol-w:calc(var(--s-16)*4-var(--s-2))]";

// The chosen row keeps its accent ground, a little deeper on hover.
const chosenHover =
  "hover:bg-[color-mix(in_srgb,var(--accent)_22%,transparent)]";

/**
 * The second column: a heading, a plain list of what the chosen destination
 * holds, and an add button at its foot. Give it the height of its place; only
 * the list scrolls.
 */
export function ListColumn({
  title,
  waitingCount,
  groups,
  selectedId,
  onSelect,
  addLabel,
  onAdd,
  emptyLine,
  className,
}: ListColumnProps) {
  const empty = groups.every((group) => group.items.length === 0);
  return (
    <Surface
      className={cx(
        "flex w-(--lcol-w) min-w-[0] flex-none flex-col gap-2 p-2",
        columnWidths,
        className,
      )}
    >
      <div className="flex flex-none items-center gap-2 px-3 pt-2">
        <span className="type-heading min-w-[0] flex-1">{title}</span>
        {waitingCount ? (
          <WaitingCount count={waitingCount} form="wide" />
        ) : null}
      </div>
      <div className="flex min-h-[0] flex-1 flex-col gap-2 overflow-auto [scrollbar-width:thin]">
        {empty ? (
          <EmptyLine className="p-3">{emptyLine}</EmptyLine>
        ) : (
          groups.map((group) => (
            <div key={group.id} className="flex flex-col">
              {group.label ? (
                <Label
                  icon={group.waiting ? <Dot kind="warning" /> : undefined}
                >
                  {group.label}
                </Label>
              ) : null}
              <List kind="inset" className="p-[0px]!">
                {group.items.map((item) => (
                  <ListColumnRow
                    key={item.id}
                    entry={item}
                    selected={item.id === selectedId}
                    onSelect={onSelect}
                  />
                ))}
              </List>
            </div>
          ))
        )}
      </div>
      {addLabel ? (
        <div className="flex-none pt-1">
          <Button block icon={<Icon icon={Plus} small />} onClick={onAdd}>
            {addLabel}
          </Button>
        </div>
      ) : null}
    </Surface>
  );
}

function ListColumnRow({
  entry,
  selected,
  onSelect,
}: {
  entry: ListColumnItem;
  selected: boolean;
  onSelect?: (itemId: string) => void;
}) {
  const end =
    entry.end || entry.locked ? (
      <>
        {entry.end}
        {entry.locked ? (
          <Icon icon={Lock} small label="Only an admin may change it" />
        ) : null}
      </>
    ) : undefined;
  return (
    <Row
      selected={selected || entry.chosen}
      onClick={() => onSelect?.(entry.id)}
      data-state={entry.state}
      leading={entry.lead}
      title={entry.title}
      description={entry.waiting ? <WaitingToSendMark /> : entry.description}
      end={end}
      // The focus ring is drawn on the row's button: it takes the row's corner.
      className={cx(
        "[&>button]:rounded-[inherit]",
        (selected || entry.chosen) && chosenHover,
      )}
    />
  );
}

/** One search result: the destination's icon, its title, and the path to its page. */
export type ListResult = {
  id: string;
  icon: PhosphorIcon;
  title: string;
  /** From the destination to the page; the last part is the page. */
  path: string[];
  state?: ListColumnState;
};

export type ListResultsProps = {
  /** The typed words, marked in each title. */
  query: string;
  results: ListResult[];
  /** A touch leads to that page. */
  onChoose?: (resultId: string) => void;
  className?: string;
};

/**
 * While a search is typed, its results take the place of the second and third
 * columns as one wide list. The side bar stays.
 */
export function ListResults({
  query,
  results,
  onChoose,
  className,
}: ListResultsProps) {
  const count = results.length;
  return (
    <Surface
      className={cx("flex min-w-[0] flex-1 flex-col gap-1 p-2", className)}
    >
      <div className="type-label px-3 pt-2 pb-1 text-text-2">
        <b className="[font-weight:600] text-text">
          {count} {count === 1 ? "result" : "results"}
        </b>{" "}
        for “{query}”
      </div>
      <List kind="inset" className="p-[0px]!">
        {results.map((result) => (
          <Row
            key={result.id}
            onClick={() => onChoose?.(result.id)}
            data-state={result.state}
            className="[&>button]:rounded-[inherit]"
            leading={
              <IconBox>
                <Icon icon={result.icon} small />
              </IconBox>
            }
            title={<Highlight text={result.title} query={query} />}
            description={<Path parts={result.path} />}
          />
        ))}
      </List>
    </Surface>
  );
}
