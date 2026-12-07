import {
  CloudSlash,
  MagnifyingGlass,
  type Icon as PhosphorIcon,
} from "@heem/assets/icons";
import {
  Fragment,
  type HTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  useId,
  useRef,
} from "react";
import { Icon } from "../../../core/icon/Icon";
import { Menu, MenuItem, MenuSeparator } from "../../../core/menu/Menu";
import { cx, useControlled } from "../../../core/shared/hooks";
import {
  actionOfKey,
  filterGroups,
  firstReachableId,
  flatten,
  moveHighlight,
  type PanelEntry,
  searchKeepsKey,
  showsSearchLine,
} from "./action-panel";

/** A pointer state drawn as a still (see the README, "Pointer states as stills"). */
export type ActionPanelState = "hover" | "active" | "focus";

export type PanelAction = PanelEntry & {
  /** The icon before the words. A line that only tells has none. */
  icon?: PhosphorIcon;
  /** The Ctrl key, in plain words: `Ctrl P`, `Ctrl ⇧ C`, `Ctrl ⌫`; Enter is `↵`. */
  keyHint?: string;
  /** The last action of a group, in the danger colour. */
  danger?: boolean;
  /** Why a dimmed action cannot work now: "Home cannot be reached". */
  reason?: string;
  /** What a line that only tells shows (the tray's connection line). */
  statusContent?: ReactNode;
  /** For a still of the pointer: drawn as pointed at, pressed or focused. */
  state?: ActionPanelState;
};

export type ActionPanelGroup = {
  /** A divider is drawn between groups. */
  actions: PanelAction[];
};

/** Keyboard shows the keys; touch is a held row or a right click; tray is the tray icon's menu. */
export type ActionPanelForm = "keyboard" | "touch" | "tray";

export type ActionPanelProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "onSelect" | "role" | "onKeyDown" | "autoFocus"
> & {
  /**
   * The actions in groups: what every item can do, what this kind can do,
   * and Delete last.
   */
  groups: ActionPanelGroup[];
  form?: ActionPanelForm;
  /**
   * The highlighted action. Without it the panel starts on the first one that
   * can be reached; `null` highlights none (a still of the panel at rest).
   */
  highlightedId?: string | null;
  defaultHighlightedId?: string | null;
  onHighlight?: (id: string | null | undefined) => void;
  /** The typed words in the search line (only with more than eight actions). */
  query?: string;
  defaultQuery?: string;
  onQueryChange?: (query: string) => void;
  /** Called with the action's id when it is chosen with Enter, a press or its key. */
  onChoose?: (id: string) => void;
  /** Called with Esc, and after a choice. */
  onClose?: () => void;
  /** What the panel is, for a screen reader. */
  label?: string;
  /** Where glass cannot blur: the flat glass ground. */
  fallback?: "no-blur";
  /** The focus goes into the panel when it appears: the search line, or the list. */
  focusOnOpen?: boolean;
};

const widths = "w-[320px] max-w-full in-[.compact]:w-[304px]";
const trayWidths = "w-[256px] max-w-full in-[.compact]:w-[240px]";

// The words of the search line.
const searchPlaceholder = "Search the actions";

// Eight actions of control height: the list scrolls past them.
const listMax =
  "max-h-[calc(var(--control-h)*8)] overflow-y-auto overscroll-contain [scrollbar-width:thin]";

const lit = "bg-accent-soft!";
const litDanger =
  "bg-[color-mix(in_srgb,var(--danger)_8%,var(--glass-solid))]!";

// The ground of the menu (core's thick glass with the smaller corner), for the
// panel with a search line, which cannot sit inside the menu's own role.
const glassGround =
  "rounded-md border border-solid border-glass-edge bg-glass-thick " +
  "shadow-[var(--shadow-3),inset_0_1px_0_var(--glass-edge)] " +
  "backdrop-blur-glass backdrop-saturate-[var(--glass-saturate)] " +
  "supports-[not(backdrop-filter:blur(1px))]:backdrop-filter-none " +
  "supports-[not(backdrop-filter:blur(1px))]:bg-glass-flat " +
  "[@media(prefers-reduced-transparency:reduce)]:backdrop-filter-none " +
  "[@media(prefers-reduced-transparency:reduce)]:bg-glass-solid " +
  "[@media(prefers-reduced-transparency:reduce)]:border-line";

/** Keeps the highlighted action in view inside the scrolling list. */
function reveal(item: HTMLElement | null, scroller: HTMLElement | null) {
  if (!item || !scroller) return;
  const top = item.offsetTop - scroller.offsetTop;
  const bottom = top + item.offsetHeight;
  if (top < scroller.scrollTop) scroller.scrollTop = top;
  else if (bottom > scroller.scrollTop + scroller.clientHeight) {
    scroller.scrollTop = bottom - scroller.clientHeight;
  }
}

/**
 * The more actions of the highlighted thing, as one menu. With a keyboard each
 * action ends in its Ctrl key and a search line shows above eight actions. The
 * arrows skip a dimmed action and its key does nothing. By touch it is the menu
 * of a held row: no keys, no search line, long names wrap.
 */
export function ActionPanel({
  groups,
  form = "keyboard",
  highlightedId,
  defaultHighlightedId,
  onHighlight,
  query,
  defaultQuery,
  onQueryChange,
  onChoose,
  onClose,
  label = "More actions",
  fallback,
  focusOnOpen,
  className,
  ...rest
}: ActionPanelProps) {
  const touch = form === "touch";
  const tray = form === "tray";
  const [typed, setTyped] = useControlled(
    query,
    defaultQuery ?? "",
    onQueryChange,
  );
  const [marked, setMarked] = useControlled<string | null | undefined>(
    highlightedId,
    defaultHighlightedId,
    onHighlight,
  );
  const panel = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);

  const uid = useId();
  const listId = `${uid}-list`;
  const withSearch = showsSearchLine(groups, touch);
  const shown = withSearch ? filterGroups(groups, typed) : groups;
  const entries = flatten(shown);
  // The first one that can be reached, where the marked one is not on show.
  const onShow = entries.some(
    (entry) =>
      entry.id === marked &&
      !entry.disabled &&
      entry.statusContent === undefined,
  );
  const current: string | undefined =
    marked === null
      ? undefined
      : onShow
        ? (marked ?? undefined)
        : firstReachableId(entries);

  // The one flow of a choice: the action runs, then the panel closes, once.
  // A press goes through here too (the menu's own close for "select" is left out).
  // An id that is one token, whatever the action's own id holds.
  const optionId = (id: string) =>
    `${uid}-option-${entries.findIndex((entry) => entry.id === id)}`;

  const choose = (id: string) => {
    onChoose?.(id);
    onClose?.();
  };

  const moveTo = (id: string | undefined) => {
    if (id === undefined) return;
    setMarked(id);
    const item = panel.current?.querySelector<HTMLElement>(
      `[data-action-id="${CSS.escape(id)}"]`,
    );
    reveal(item ?? null, scroller.current);
    // Without a search line the focus follows the highlight, for a screen reader.
    if (!withSearch) item?.focus({ preventScroll: true });
  };

  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const { key } = event;
    if (
      key === "ArrowDown" ||
      key === "ArrowUp" ||
      key === "Home" ||
      key === "End"
    ) {
      event.preventDefault();
      moveTo(moveHighlight(entries, current, key));
      return;
    }
    if (key === "Enter") {
      event.preventDefault();
      if (current !== undefined) choose(current);
      return;
    }
    // Only a keyboard has the keys; a dimmed action never answers.
    if (touch) return;
    const action = actionOfKey(flatten(groups), event);
    if (action) {
      event.preventDefault();
      choose(action.id);
    }
  };

  // The search line is outside the menu, so the menu's own keys do not reach
  // it: it closes on Esc and Tab, and shares the menu's keys for the rest.
  const onSearchKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onClose?.();
    } else if (event.key === "Tab") {
      onClose?.();
    } else if (!searchKeepsKey(event, event.currentTarget.value)) {
      onKeyDown(event);
    }
  };

  const rowOf = (action: PanelAction) => {
    if (action.statusContent !== undefined) {
      return (
        <div
          key={action.id}
          className="flex h-control items-center gap-2 px-3 type-body"
        >
          {action.statusContent}
        </div>
      );
    }
    const why = action.disabled ? action.reason : undefined;
    const isLit = action.id === current;
    return (
      <MenuItem
        key={action.id}
        data-action-id={action.id}
        data-state={action.state}
        id={withSearch ? optionId(action.id) : undefined}
        aria-selected={withSearch ? isLit : undefined}
        icon={action.icon ? <Icon icon={action.icon} small /> : undefined}
        keyHint={touch ? undefined : action.keyHint}
        danger={action.danger}
        disabled={action.disabled}
        onSelect={() => choose(action.id)}
        onPointerMove={() => {
          if (!action.disabled && action.id !== current) setMarked(action.id);
        }}
        className={cx(
          isLit && (action.danger ? litDanger : lit),
          touch && "h-auto! min-h-control whitespace-normal! py-2",
          why && "h-auto! min-h-control py-2",
        )}
      >
        {why ? (
          <span className="flex min-w-[0] flex-1 flex-col">
            <span className={cx(!touch && "truncate")}>{action.label}</span>
            <span className="type-caption flex items-center gap-1 whitespace-normal normal-case [letter-spacing:0]! text-text-2">
              <Icon
                icon={CloudSlash}
                style={{ width: "var(--s-3)", height: "var(--s-3)" }}
              />
              {why}
            </span>
          </span>
        ) : (
          <span className={cx("min-w-[0] flex-1", !touch && "truncate")}>
            {action.label}
          </span>
        )}
      </MenuItem>
    );
  };

  const body = shown.map((group, place) => (
    // A group has no name of its own; the place in the list is its key.
    <Fragment key={place}>
      {place > 0 ? <MenuSeparator /> : null}
      {group.actions.map(rowOf)}
    </Fragment>
  ));

  const frame = cx(
    tray ? trayWidths : widths,
    fallback === "no-blur" && "bg-glass-flat! backdrop-filter-none!",
    className,
  );

  if (!withSearch) {
    return (
      <Menu
        ref={panel}
        label={label}
        autoFocus={focusOnOpen ? ("list" as const) : undefined}
        // A press closes through `choose`; the menu's own "select" is left out.
        onClose={(reason) => {
          if (reason !== "select") onClose?.();
        }}
        onKeyDown={onKeyDown}
        className={frame}
        {...rest}
      >
        {body}
      </Menu>
    );
  }

  // With a search line the panel is a combobox: the line is outside the list,
  // keeps the focus, and names the highlighted result with aria-activedescendant.
  return (
    <div
      ref={panel}
      data-glass=""
      className={cx("flex flex-col p-1", glassGround, frame)}
      {...rest}
    >
      <div className="flex h-control flex-none items-center gap-2 px-3 type-body text-text [caret-color:var(--accent)]">
        <Icon icon={MagnifyingGlass} small className="text-text-2" />
        <input
          type="text"
          role="combobox"
          aria-label={searchPlaceholder}
          aria-autocomplete="list"
          aria-haspopup="listbox"
          aria-expanded={entries.length > 0}
          aria-controls={entries.length > 0 ? listId : undefined}
          aria-activedescendant={
            current !== undefined && entries.length > 0
              ? optionId(current)
              : undefined
          }
          placeholder={searchPlaceholder}
          value={typed}
          // biome-ignore lint/a11y/noAutofocus: the panel is opened by a key and takes the focus
          autoFocus={focusOnOpen}
          onKeyDown={onSearchKeyDown}
          onChange={(event) => {
            const next = event.target.value;
            setTyped(next);
            // The first match is highlighted.
            setMarked(firstReachableId(flatten(filterGroups(groups, next))));
          }}
          className="min-w-[0] flex-1 appearance-none bg-transparent outline-none placeholder:text-text-3"
        />
      </div>
      <MenuSeparator />
      {entries.length === 0 ? (
        <div role="status" className="p-3 type-body text-text-2">
          No action called “{typed.trim()}”.
        </div>
      ) : (
        <Menu
          id={listId}
          role="listbox"
          label={label}
          narrow
          onClose={(reason) => {
            if (reason !== "select") onClose?.();
          }}
          onKeyDown={onKeyDown}
          className="rounded-none! border-0! bg-transparent! p-0! shadow-none! backdrop-filter-none!"
        >
          <div ref={scroller} className={cx("flex flex-col", listMax)}>
            {body}
          </div>
        </Menu>
      )}
    </div>
  );
}
