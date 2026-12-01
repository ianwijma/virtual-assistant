import { MagnifyingGlass } from "@heem/assets/icons";
import {
  type KeyboardEvent,
  type ReactNode,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Glass } from "../glass";
import { resultsCommitted } from "../trial/hud";
import { AREAS, filterRows, makeRows } from "./data";
import { ICON_MAP } from "./icons";
import { VirtualList } from "./VirtualList";

const ROW_H = 36; // --row-h in the compact density
const CHIPS = ["All", ...AREAS];

const MENU: { group: string; items: [string, string, boolean?][] }[] = [
  {
    group: "Every item",
    items: [
      ["Open", "Ctrl O"],
      ["Copy", "Ctrl C"],
      ["Pin to top", "Ctrl P"],
    ],
  },
  {
    group: "This kind",
    items: [
      ["Share", "Ctrl S"],
      ["Rename", "Ctrl R"],
    ],
  },
  { group: "", items: [["Delete", "Ctrl D", true]] },
];
const MENU_FLAT = MENU.flatMap((g) => g.items);

interface Props {
  /** The widened "talk" layout, with a figure slot on the left. */
  talk: boolean;
  /** What is drawn behind the glass panel (our own backdrop, or nothing). */
  backdrop?: ReactNode;
  /** Filled by the figure page. Rendered inside the slot. */
  figure?: ReactNode;
  /** More glass inside the panel's box (the trial's draggable menu). */
  extra?: ReactNode;
}

// The 100,000 rows and their index are built once for the app.
let rowsCache: ReturnType<typeof makeRows> | null = null;
function getRows() {
  rowsCache ??= makeRows();
  return rowsCache;
}

/** The launcher content. The same tree is used by the CSS and canvas forms. */
export function Launcher({ talk, backdrop, figure, extra }: Props) {
  const rows = getRows();
  const [query, setQuery] = useState("");
  const [chip, setChip] = useState(0);
  const [sel, setSel] = useState(0);
  const [menu, setMenu] = useState(-1); // -1 closed
  const [flash, setFlash] = useState(-1);
  const input = useRef<HTMLInputElement>(null);

  const deferred = useDeferredValue(query);
  const hits = useMemo(
    () => filterRows(rows, deferred, chip - 1),
    [rows, deferred, chip],
  );

  // The results of this query are in the DOM: the trial times key presses to
  // the first frame painted after this.
  useEffect(() => {
    resultsCommitted(deferred);
  }, [deferred]);

  // Selection follows a new list back to the top.
  useEffect(() => setSel(0), [hits]);

  useEffect(() => {
    input.current?.focus();
  }, []);

  const flashRow = (i: number) => {
    setFlash(i);
    window.setTimeout(() => setFlash(-1), 260);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const k = e.key;
    if (e.ctrlKey && k.toLowerCase() === "k") {
      e.preventDefault();
      setMenu((m) => (m < 0 ? 0 : -1));
    } else if (k === "Escape") {
      e.preventDefault();
      if (menu >= 0) setMenu(-1);
      else if (query) setQuery("");
    } else if (k === "Tab") {
      e.preventDefault();
      setMenu(-1);
      setChip((c) => (c + (e.shiftKey ? -1 : 1) + CHIPS.length) % CHIPS.length);
    } else if (k === "ArrowDown" || k === "ArrowUp") {
      e.preventDefault();
      const d = k === "ArrowDown" ? 1 : -1;
      if (menu >= 0)
        setMenu((m) => (m + d + MENU_FLAT.length) % MENU_FLAT.length);
      else setSel((s) => Math.max(0, Math.min(hits.length - 1, s + d)));
    } else if (k === "PageDown" || k === "PageUp") {
      e.preventDefault();
      const d = k === "PageDown" ? 8 : -8;
      setSel((s) => Math.max(0, Math.min(hits.length - 1, s + d)));
    } else if (k === "Enter") {
      e.preventDefault();
      if (menu >= 0) setMenu(-1);
      else if (hits.length) flashRow(sel);
    }
  };

  return (
    <div className={`launcher-stage${talk ? " is-talk" : ""}`}>
      <div className="panel-wrap">
        {backdrop}
        <Glass kind="panel" className="launcher">
          <div
            className="figure-column"
            data-figure-slot
            aria-hidden={!talk}
            style={{ display: talk ? undefined : "none" }}
          >
            {figure}
          </div>
          {/* biome-ignore lint/a11y/noStaticElementInteractions: key handling only */}
          <div className="launcher-main" onKeyDown={onKeyDown}>
            <div className="search">
              <MagnifyingGlass />
              <input
                ref={input}
                className="search-input"
                value={query}
                placeholder="Search commands, views and applications"
                onChange={(e) => setQuery(e.target.value)}
                onBlur={() =>
                  requestAnimationFrame(() => input.current?.focus())
                }
                spellCheck={false}
                autoComplete="off"
              />
            </div>
            <div className="chips">
              {CHIPS.map((c, i) => (
                <button
                  type="button"
                  key={c}
                  tabIndex={-1}
                  className={`chip${i === chip ? " accent" : ""}`}
                  onClick={() => setChip(i)}
                >
                  {c}
                </button>
              ))}
            </div>
            <hr className="divider" />
            <VirtualList
              className="results"
              count={hits.length}
              rowHeight={ROW_H}
              active={sel}
              renderRow={(i) => {
                const r = rows.get(hits[i]);
                const Icon = ICON_MAP[r.icon];
                return (
                  // biome-ignore lint/a11y/useKeyWithClickEvents: the search field owns the keyboard
                  <div
                    key={hits[i]}
                    className={`row${i === sel ? " is-selected" : ""}${i === flash ? " is-flash" : ""}`}
                    style={{ height: ROW_H }}
                    role="option"
                    tabIndex={-1}
                    aria-selected={i === sel}
                    onClick={() => setSel(i)}
                  >
                    <Icon />
                    <span className="grow">
                      <span className="row-title">{r.title}</span>
                      <span className="row-sub">{r.sub}</span>
                    </span>
                    {i === sel ? (
                      <span className="kbd">↵</span>
                    ) : r.key ? (
                      <span className="kbd">{r.key}</span>
                    ) : null}
                  </div>
                );
              }}
            />
            {hits.length === 0 && (
              <div className="empty t-3">Nothing matches “{deferred}”</div>
            )}
            <div className="foot">
              <span className="avatar sm">A</span>
              <span className="t-label">Alex</span>
              <span className="chip success">
                <span className="dot" />
                Online
              </span>
              <span className="t-label t-2 count">
                {hits.length.toLocaleString("en")} results
              </span>
              <span className="sp" />
              <span className="hint">
                <span className="kbd">↵</span>Open
              </span>
              <span className="hint">
                <span className="kbd">Ctrl K</span>Actions
              </span>
            </div>
          </div>
        </Glass>
        {/* A sibling of the panel, not a child, so that its backdrop is the
            whole panel with the list (a nested backdrop-filter is a
            backdrop root of its own in Chromium-like engines). */}
        {menu >= 0 && (
          <Glass kind="menu" className="action-menu">
            {MENU.map((g) => (
              <div key={g.group || "last"} className="menu-group">
                {g.group && <div className="t-caption">{g.group}</div>}
                {g.items.map(([label, key, danger]) => {
                  const idx = MENU_FLAT.findIndex((m) => m[0] === label);
                  return (
                    <div
                      key={label}
                      className={`row menu-row${idx === menu ? " is-selected" : ""}${danger ? " danger" : ""}`}
                    >
                      <span className="grow">{label}</span>
                      <span className="kbd">{key}</span>
                    </div>
                  );
                })}
              </div>
            ))}
          </Glass>
        )}
        {extra}
      </div>
    </div>
  );
}
