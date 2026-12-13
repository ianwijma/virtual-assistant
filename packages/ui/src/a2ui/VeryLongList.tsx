import { type ReactNode, useState } from "react";
import { Row } from "../core/row/Row";

export type VeryLongListRow = {
  title: string;
  description?: string;
};

export type VeryLongListViewProps = {
  rows: readonly VeryLongListRow[];
  /** The height of the window, in pixels. */
  height?: number;
  /** The height of one row, in pixels. All rows have the same height. */
  rowHeight?: number;
};

// Rows drawn above and below the window, so a quick scroll shows no gap.
const spare = 4;

/**
 * A list of any length. Only the rows in the window (and a few beside it) are
 * drawn; a spacer gives the scroll bar the height of the whole list.
 */
export function VeryLongListView({
  rows,
  height = 320,
  rowHeight = 56,
}: VeryLongListViewProps) {
  const [top, setTop] = useState(0);
  const first = Math.max(0, Math.floor(top / rowHeight) - spare);
  const last = Math.min(
    rows.length,
    Math.ceil((top + height) / rowHeight) + spare,
  );
  const drawn: ReactNode[] = [];
  for (let index = first; index < last; index++) {
    const row = rows[index];
    if (!row) continue;
    drawn.push(
      <div
        key={index}
        data-row-index={index}
        className="absolute inset-x-0"
        style={{ top: index * rowHeight, height: rowHeight }}
      >
        <Row
          title={row.title}
          description={row.description}
          className="h-full"
        />
      </div>,
    );
  }
  return (
    <div
      data-a2ui-very-long-list=""
      className="overflow-y-auto rounded-lg border border-line border-solid"
      style={{ height }}
      onScroll={(event) => setTop(event.currentTarget.scrollTop)}
    >
      <div className="relative" style={{ height: rows.length * rowHeight }}>
        {drawn}
      </div>
    </div>
  );
}
