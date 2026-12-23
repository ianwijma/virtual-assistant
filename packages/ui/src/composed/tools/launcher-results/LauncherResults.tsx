import { type Icon as PhosphorIcon, PushPin } from "@heem/assets/icons";
import { Fragment, useEffect, useRef, useState } from "react";
import { Icon } from "../../../core/icon/Icon";
import { Key, Keys } from "../../../core/key/Key";
import { EmptyLine, Label } from "../../../core/label/Label";
import { List, Row, RowNumber, RowTime } from "../../../core/row/Row";
import { Highlight } from "../../../core/search/Search";
import { cx } from "../../../core/shared/hooks";

/** The Enter key as the page draws it. */
export const enterKey = "↵";

/** A pointer state drawn as a still (see the README, "Pointer states as stills"). */
export type LauncherRowState = "hover" | "active" | "focus";

export type LauncherResultRow = {
  /** What Enter or a press hands back. */
  id: string;
  /** The row's icon. The assistant's rows show an icon too, never a drawn character. */
  icon: PhosphorIcon;
  /**
   * An image of its own (a data or file address), such as an application's
   * icon. Drawn as an image element in the icon's size; `icon` shows instead
   * while it is absent or cannot be shown.
   */
  iconUrl?: string;
  /** The title. The typed words in it are marked. */
  title: string;
  /** The quiet second part, on the same line. */
  description?: string;
  /** A running time, such as a timer's: "07:12". */
  time?: string;
  /** How long ago, in the quiet small type (the dense list). */
  age?: string;
  /** A pinned clipboard entry: a pin at the end. */
  pinned?: boolean;
  /** The action's own keys, such as ["Ctrl", "Shift", "V"]. */
  keys?: string[];
  /** Home cannot be reached and the action needs it: dimmed, not pressable. */
  disabled?: boolean;
  /** For a still of the pointer: drawn as pointed at, pressed or focused. */
  state?: LauncherRowState;
};

export type LauncherResultGroup = {
  /** The small label over the group. A list without groups has none. */
  label?: string;
  rows: LauncherResultRow[];
};

export type LauncherResultsProps = {
  /** The groups in order. A group with nothing in it is not drawn. */
  groups: LauncherResultGroup[];
  /** The highlighted row. Its key hint is Enter. */
  highlightedId?: string;
  /** The typed words, marked in each title. */
  query?: string;
  /** The dense list: shorter rows and tighter labels (the notification centre). */
  dense?: boolean;
  /** One sentence at the head of the list, such as "Nothing matches “zxq”.". */
  note?: string;
  /** The highlighted row shows Enter. Off where Enter does nothing, as on the page's notification list. */
  enterHint?: boolean;
  /** The list is empty: this sentence stands centred. */
  empty?: string;
  onChoose?: (id: string) => void;
  className?: string;
};

/** The row's icon: its own image when it has one and it loads, else the glyph. */
function RowLeading({
  icon,
  iconUrl,
}: {
  icon: PhosphorIcon;
  iconUrl?: string;
}) {
  const [failedUrl, setFailedUrl] = useState<string | undefined>();
  if (iconUrl && iconUrl !== failedUrl) {
    return (
      <img
        src={iconUrl}
        alt=""
        aria-hidden
        draggable={false}
        onError={() => setFailedUrl(iconUrl)}
        className="block flex-none object-contain"
        style={{ width: "var(--icon)", height: "var(--icon)" }}
      />
    );
  }
  return <Icon icon={icon} />;
}

// The label sits 8 over and 4 under; the first one has 4 over. Dense: 4 over, none under.
const labelUsual = "px-3 pt-2 pb-1 first:pt-1";
const labelDense = "px-3 pt-1 pb-[0px]";

function ResultRow({
  row,
  highlighted,
  query,
  dense,
  enterHint,
  onChoose,
}: {
  row: LauncherResultRow;
  highlighted: boolean;
  query: string;
  dense?: boolean;
  enterHint: boolean;
  onChoose?: (id: string) => void;
}) {
  const showKeys = !row.disabled && !highlighted && row.keys;
  const showEnter = highlighted && enterHint && !row.disabled;
  const end =
    row.time || row.age || row.pinned || showKeys || showEnter ? (
      <>
        {row.pinned ? <Icon icon={PushPin} /> : null}
        {row.time ? <RowNumber>{row.time}</RowNumber> : null}
        {row.age ? <RowTime>{row.age}</RowTime> : null}
        {showEnter ? <Key>{enterKey}</Key> : null}
        {showKeys && row.keys ? <Keys keys={row.keys} /> : null}
      </>
    ) : undefined;
  return (
    <Row
      inline
      selected={highlighted}
      disabled={row.disabled}
      data-state={row.state}
      data-highlighted={highlighted || undefined}
      onClick={() => onChoose?.(row.id)}
      leading={<RowLeading icon={row.icon} iconUrl={row.iconUrl} />}
      title={<Highlight text={row.title} query={query} />}
      description={row.description}
      end={end}
      className={cx(
        "py-[0px]!",
        dense ? "min-h-[calc(var(--control-h)-var(--s-1))]!" : "",
      )}
    />
  );
}

/**
 * The list under the head of the desktop launcher: what is running now, then
 * every action; or, while typing, the results in small groups with the typed
 * words marked. It grows, scrolls inside its window and is never glass.
 */
export function LauncherResults({
  groups,
  highlightedId,
  query = "",
  dense,
  note,
  enterHint = true,
  empty,
  onChoose,
  className,
}: LauncherResultsProps) {
  const drawn = groups.filter((group) => group.rows.length > 0);
  // The list takes no ref, so a hidden mark in it leads to its own box.
  const listMark = useRef<HTMLSpanElement | null>(null);
  // The highlighted row stays on show when the highlight moves. Only the
  // list's own box scrolls, and not at all when the row is already in view.
  useEffect(() => {
    if (highlightedId === undefined) return;
    const box = listMark.current?.parentElement;
    const row = box?.querySelector<HTMLElement>("[data-highlighted]");
    if (!box || !row) return;
    const boxRect = box.getBoundingClientRect();
    const rowRect = row.getBoundingClientRect();
    if (rowRect.top < boxRect.top) {
      box.scrollTop -= boxRect.top - rowRect.top;
    } else if (rowRect.bottom > boxRect.bottom) {
      box.scrollTop += rowRect.bottom - boxRect.bottom;
    }
  }, [highlightedId]);
  return (
    <List
      kind="inset"
      data-launcher-results=""
      className={cx(
        "min-h-[0] flex-1 overflow-y-auto [scrollbar-width:thin]",
        className,
      )}
    >
      <span ref={listMark} hidden />
      {empty ? (
        <div className="flex flex-1 items-center justify-center p-6 text-center">
          <EmptyLine className="max-w-[32ch] p-[0]!">{empty}</EmptyLine>
        </div>
      ) : null}
      {note ? <EmptyLine className="px-3! py-2!">{note}</EmptyLine> : null}
      {drawn.map((group, place) => (
        // A group is told apart by its label; an unlabelled list has one group.
        // The labels and rows stay direct children of the list, as on the page.
        <Fragment key={group.label ?? `group-${place}`}>
          {group.label ? (
            <Label className={dense ? labelDense : labelUsual}>
              {group.label}
            </Label>
          ) : null}
          {group.rows.map((row) => (
            <ResultRow
              key={row.id}
              row={row}
              highlighted={row.id === highlightedId}
              query={query}
              dense={dense}
              enterHint={enterHint}
              onChoose={onChoose}
            />
          ))}
        </Fragment>
      ))}
    </List>
  );
}
