import {
  type ReactNode,
  type UIEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

interface Props {
  count: number;
  rowHeight: number;
  /** Index to keep in view, or -1. */
  active: number;
  renderRow: (index: number) => ReactNode;
  className?: string;
}

const OVERSCAN = 6;

/** A small windowing list: only the rows in view are in the DOM. */
export function VirtualList({
  count,
  rowHeight,
  active,
  renderRow,
  className,
}: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const [height, setHeight] = useState(300);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    setHeight(el.clientHeight);
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // A new list (count changed) starts at the top.
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = 0;
  }, [count]);

  // Keep the active row in view.
  useEffect(() => {
    const el = ref.current;
    if (!el || active < 0) return;
    const y = active * rowHeight;
    if (y < el.scrollTop) el.scrollTop = y;
    else if (y + rowHeight > el.scrollTop + el.clientHeight)
      el.scrollTop = y + rowHeight - el.clientHeight;
  }, [active, rowHeight]);

  const onScroll = useCallback(
    (e: UIEvent<HTMLDivElement>) => setTop(e.currentTarget.scrollTop),
    [],
  );

  const first = Math.max(0, Math.floor(top / rowHeight) - OVERSCAN);
  const last = Math.min(
    count - 1,
    Math.ceil((top + height) / rowHeight) + OVERSCAN,
  );
  const rows: ReactNode[] = [];
  for (let i = first; i <= last; i++) rows.push(renderRow(i));

  return (
    <div ref={ref} className={className} onScroll={onScroll}>
      <div style={{ height: count * rowHeight, position: "relative" }}>
        <div style={{ transform: `translateY(${first * rowHeight}px)` }}>
          {rows}
        </div>
      </div>
    </div>
  );
}
