import {
  CaretDown,
  CaretLeft,
  Check,
  DownloadSimple,
  Pencil,
  Play,
  Star,
  Stop,
  X,
} from "@heem/assets/icons";
import { AnimatePresence, motion } from "motion/react";
import {
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createPortal } from "react-dom";
import { Sheet, SheetLayer } from "../../composed/frames/sheet/Sheet";
import { useMotionTokens } from "../../motion";
import { Button } from "../button/Button";
import { Field } from "../field/Field";
import { IconBox } from "../icon/Icon";
import { EmptyLine, NoteError } from "../label/Label";
import { MenuHeading } from "../menu/Menu";
import { Loader } from "../progress/Progress";
import { List, Row, RowChevron, RowValue } from "../row/Row";
import { Highlight, Search } from "../search/Search";
import { cx, useIsReducedMotion } from "../shared/hooks";
import { Glass } from "../surface/Surface";
import {
  closedSelector,
  countWords,
  favouriteGroups,
  findEntry,
  listSlots,
  providerCount,
  rowControls,
  rowKeyTarget,
  type SelectorCallbacks,
  type SelectorEntry,
  type SelectorEntryKey,
  type SelectorEvent,
  type SelectorGroup,
  type SelectorProvider,
  type SelectorRowControls,
  type SelectorSlots,
  type SelectorState,
  type SelectorView,
  sameEntry,
  searchEntries,
  selectorStep,
} from "./selector";

export type SelectorProps = SelectorCallbacks & {
  /** What the selector is for, above the button. Without one, give `aria-label`. */
  label?: string;
  "aria-label"?: string;
  id?: string;
  /** The title of the first panel, such as "Choose a voice". */
  title: string;
  /** The word for one entry and for several: `{ one: "voice", other: "voices" }`. */
  entryNoun: { one: string; other: string };
  providers: readonly SelectorProvider[];
  chosen?: SelectorEntryKey;
  /** Left out, there is no Favourites entry. */
  favourites?: readonly SelectorEntryKey[];
  /** The entry whose preview is playing. */
  previewing?: SelectorEntryKey;
  /** Asks the host to load a provider's entries, when they are first needed. */
  onLoadEntries?: (providerId: string) => void;
  /**
   * Called whenever the popup closes, for any reason: a choice, Escape, the
   * close button, a press outside or the sheet dismissed. A host can stop a
   * playing preview here.
   */
  onClose?: () => void;
  /** The sentence a preview speaks. The field shows when `onPreviewSentenceChange` is given. */
  previewSentence?: string;
  /** What Reset puts back. Left out, there is no Reset. */
  previewSentenceDefault?: string;
  onPreviewSentenceChange?: (sentence: string) => void;
  /** The words of the row that chooses a typed name (shown with `onChooseByName`). */
  chooseByNameTitle?: string;
  chooseByNameHint?: string;
  disabled?: boolean;
  /** Goes on the outer element, with the label. */
  className?: string;
};

/** Below this width the popup is a sheet from the bottom, as the admin panel's phone layout. */
const phoneQuery = "(max-width: 599px)";

function subscribePhone(onChange: () => void) {
  const list = window.matchMedia(phoneQuery);
  list.addEventListener("change", onChange);
  return () => list.removeEventListener("change", onChange);
}

const themeClass = /(^|\s)(light|dark|compact|accent-[\w-]+)(\s|$)/;

/** The nearest element that sets the scheme, the density or the accent; else the body. */
function themeHost(from: HTMLElement | null): HTMLElement {
  for (let at = from?.parentElement; at; at = at.parentElement) {
    if (themeClass.test(at.className)) return at;
  }
  return document.body;
}

function usePhone() {
  return useSyncExternalStore(
    subscribePhone,
    () => window.matchMedia(phoneQuery).matches,
    () => false,
  );
}

// The closed button: the frame of the select.
const frame =
  "flex h-control w-full min-w-[0] cursor-pointer select-none items-center gap-2 rounded-md border border-solid px-3 text-left " +
  "type-body text-text transition-colors duration-fast ease-standard " +
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent " +
  "disabled:pointer-events-none disabled:text-text-3 disabled:hover:bg-control";

const headWrap = "flex h-12 flex-none items-center gap-1 px-3 pt-1";
const backButton =
  "flex min-w-[0] cursor-pointer items-center gap-1 rounded-md border-0 bg-transparent p-[0px] text-left text-text " +
  "outline-solid outline-transparent outline-focus focus-visible:outline-accent [&>svg]:size-icon-sm!";

const rowSelector = "[data-selector-row] > button:first-child";

/** The small accent square of a provider's mark. */
function Mark({ small, children }: { small?: boolean; children: ReactNode }) {
  return (
    <IconBox
      accent
      aria-hidden="true"
      className={small ? "size-5!" : undefined}
    >
      {children}
    </IconBox>
  );
}

function FavouritesMark({ small }: { small?: boolean }) {
  return (
    <Mark small={small}>
      <Star weight="fill" className="text-warning" />
    </Mark>
  );
}

/** The width of each slot: the first holds a button with a size. */
function slotTemplate(slots: SelectorSlots) {
  const one = "var(--control-h)";
  return [
    slots.download ? "calc(var(--control-h) * 3 + var(--s-1))" : null,
    slots.play ? one : null,
    slots.star ? one : null,
    one,
  ]
    .filter(Boolean)
    .join(" ");
}

function Slots({
  template,
  children,
}: {
  template: string;
  children: ReactNode;
}) {
  const style: CSSProperties = { gridTemplateColumns: template };
  return (
    <span className="grid items-center justify-items-center" style={style}>
      {children}
    </span>
  );
}

type RowContext = {
  query: string;
  chosen?: SelectorEntryKey;
  favourites: readonly SelectorEntryKey[];
  previewing?: SelectorEntryKey;
  callbacks: SelectorCallbacks;
  run: (event: SelectorEvent) => void;
};

function EntryRow({
  provider,
  entry,
  controls,
  slots,
  context,
}: {
  provider: SelectorProvider;
  entry: SelectorEntry;
  controls: SelectorRowControls;
  slots: SelectorSlots;
  context: RowContext;
}) {
  const key = { providerId: provider.id, entryId: entry.id };
  const chosen = sameEntry(key, context.chosen);
  const favourite = context.favourites.some((one) => sameEntry(one, key));
  const { run } = context;
  const download = entry.download;
  return (
    <Row
      data-selector-row=""
      data-chosen={chosen ? "" : undefined}
      title={
        context.query ? (
          <Highlight text={entry.name} query={context.query} />
        ) : (
          entry.name
        )
      }
      description={entry.description}
      selected={chosen}
      // An entry that is still to be downloaded cannot be chosen.
      onClick={download ? undefined : () => run({ kind: "choose", entry: key })}
      end={
        <Slots template={slotTemplate(slots)}>
          {slots.download ? (
            <span className="justify-self-end">
              {controls.download === "button" &&
              download?.state === "available" ? (
                <Button
                  size="small"
                  icon={<DownloadSimple />}
                  aria-label={`Download ${entry.name}, ${download.size}`}
                  onClick={() => run({ kind: "download-start", entry: key })}
                >
                  {download.size}
                </Button>
              ) : null}
              {controls.download === "percent" &&
              download?.state === "downloading" ? (
                <RowValue
                  role="progressbar"
                  aria-label={`Downloading ${entry.name}`}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={download.percent}
                >
                  {download.percent}%
                </RowValue>
              ) : null}
            </span>
          ) : null}
          {slots.play ? (
            <span>
              {controls.play === "play" ? (
                <Button
                  kind="quiet"
                  size="small"
                  iconOnly
                  aria-label={`Play ${entry.name}`}
                  icon={<Play weight="fill" />}
                  onClick={() => run({ kind: "preview-start", entry: key })}
                />
              ) : null}
              {controls.play === "stop" ? (
                <Button
                  kind="primary"
                  size="small"
                  iconOnly
                  aria-label={`Stop ${entry.name}`}
                  icon={<Stop weight="fill" />}
                  onClick={() => run({ kind: "preview-stop", entry: key })}
                />
              ) : null}
              {controls.play === "cancel" ? (
                <Button
                  kind="quiet"
                  size="small"
                  iconOnly
                  aria-label={`Cancel the download of ${entry.name}`}
                  icon={<X />}
                  onClick={() => run({ kind: "download-cancel", entry: key })}
                />
              ) : null}
            </span>
          ) : null}
          {slots.star ? (
            <span>
              {/* Not newly starred before its download; a star can come off. */}
              {controls.star && (!download || favourite) ? (
                <Button
                  kind="quiet"
                  size="small"
                  iconOnly
                  aria-label={`Favourite ${entry.name}`}
                  aria-pressed={favourite}
                  className={favourite ? "text-warning!" : undefined}
                  icon={<Star weight={favourite ? "fill" : "regular"} />}
                  onClick={() =>
                    run({
                      kind: "favourite",
                      entry: key,
                      favourite: !favourite,
                    })
                  }
                />
              ) : null}
            </span>
          ) : null}
          <span
            aria-hidden="true"
            className="flex text-accent [&>svg]:size-icon-sm!"
          >
            {chosen ? <Check weight="bold" /> : null}
          </span>
        </Slots>
      }
    />
  );
}

/** Rows of entries; with `headed`, each provider's under its name. */
function EntryRows({
  groups,
  headed,
  context,
}: {
  groups: readonly SelectorGroup[];
  headed?: boolean;
  context: RowContext;
}) {
  const controlsOf = (provider: SelectorProvider, entry: SelectorEntry) =>
    rowControls(
      entry,
      sameEntry(
        { providerId: provider.id, entryId: entry.id },
        context.previewing,
      ),
      context.callbacks,
    );
  // The slots are worked out over every row shown, so the columns line up.
  const slots = listSlots(
    groups.flatMap((group) =>
      group.entries.map((entry) => controlsOf(group.provider, entry)),
    ),
  );
  return (
    <List kind="inset">
      {groups.map((group) => [
        headed ? (
          <MenuHeading key={`heading-${group.provider.id}`}>
            {group.provider.name}
          </MenuHeading>
        ) : null,
        ...group.entries.map((entry) => (
          <EntryRow
            key={`${group.provider.id}/${entry.id}`}
            provider={group.provider}
            entry={entry}
            controls={controlsOf(group.provider, entry)}
            slots={slots}
            context={context}
          />
        )),
      ])}
    </List>
  );
}

/** The count and the chevron of a row that opens a panel, over the last two slots. */
function OpensEnd({ count }: { count?: number }) {
  return (
    <Slots template="var(--control-h) var(--control-h)">
      <RowValue>{count ?? ""}</RowValue>
      <RowChevron />
    </Slots>
  );
}

type PanelProps = {
  state: SelectorState;
  props: SelectorProps;
  context: RowContext;
  panelRef: RefObject<HTMLDivElement | null>;
  onClose: () => void;
  /** The popup closes on Escape itself; a sheet's layer does it for the sheet. */
  closesOnEscape: boolean;
  autoFocusSearch: boolean;
};

function ChooseByName({
  providerId,
  props,
  run,
}: {
  providerId: string;
  props: SelectorProps;
  run: (event: SelectorEvent) => void;
}) {
  const [typing, setTyping] = useState(false);
  const [typed, setTyped] = useState("");
  const title = props.chooseByNameTitle ?? "Choose by name";
  const hint = props.chooseByNameHint ?? "Type an id the provider knows";
  const name = typed.trim();
  return (
    <div className="flex-none border-t border-solid border-line p-1">
      {typing ? (
        <form
          className="flex items-center gap-2 p-1"
          onSubmit={(event) => {
            event.preventDefault();
            if (name !== "") {
              run({
                kind: "choose-by-name",
                entry: { providerId, entryId: name },
              });
            }
          }}
        >
          <Field
            size="small"
            aria-label={title}
            placeholder={hint}
            value={typed}
            onValueChange={setTyped}
            autoFocus
            className="flex-1"
          />
          <Button
            kind="primary"
            size="small"
            type="submit"
            disabled={name === ""}
          >
            Use
          </Button>
        </form>
      ) : (
        <Row
          className="rounded-md"
          leading={<Pencil />}
          title={title}
          description={hint}
          onClick={() => setTyping(true)}
          end={<RowChevron />}
        />
      )}
    </div>
  );
}

function Panel({
  state,
  props,
  context,
  panelRef,
  onClose,
  closesOnEscape,
  autoFocusSearch,
}: PanelProps) {
  const { providers, favourites, entryNoun } = props;
  const { run } = context;
  const view = state.view;
  const provider =
    view.kind === "provider"
      ? providers.find((one) => one.id === view.providerId)
      : undefined;
  const chosenFound = findEntry(providers, props.chosen);
  const chosenName = chosenFound?.entry?.name ?? props.chosen?.entryId;

  const closeButton = (
    <Button
      kind="quiet"
      size="small"
      iconOnly
      aria-label="Close"
      icon={<X />}
      onClick={onClose}
    />
  );

  const header =
    view.kind === "providers" ? (
      <div className={headWrap}>
        <span className="min-w-[0] flex-1 truncate type-body-strong">
          {props.title}
        </span>
        {closeButton}
      </div>
    ) : (
      <div className={headWrap}>
        <button
          type="button"
          data-selector-back=""
          aria-label={`Back from ${view.kind === "favourites" ? "Favourites" : (provider?.name ?? "")}`}
          className={cx(backButton, "flex-1 type-body-strong")}
          onClick={() => run({ kind: "back" })}
        >
          <CaretLeft />
          {view.kind === "favourites" ? (
            <FavouritesMark small />
          ) : provider ? (
            <Mark small>{provider.mark}</Mark>
          ) : null}
          <span className="truncate">
            {view.kind === "favourites" ? "Favourites" : provider?.name}
          </span>
        </button>
        {closeButton}
      </div>
    );

  let body: ReactNode;
  if (state.query.trim() !== "") {
    const groups = searchEntries(providers, state.query);
    const searched = providers.filter((one) => !one.blocked);
    const loading = searched.some(
      (one) => !one.entryList || one.entryList.state === "loading",
    );
    const failedOnes = searched.flatMap((one) =>
      one.entryList?.state === "failed"
        ? [{ provider: one, message: one.entryList.message }]
        : [],
    );
    body =
      groups.length === 0 && !loading && failedOnes.length === 0 ? (
        <EmptyLine>
          No {entryNoun.other} match “{state.query.trim()}”.
        </EmptyLine>
      ) : (
        <>
          {groups.length > 0 ? (
            <EntryRows groups={groups} headed context={context} />
          ) : null}
          {failedOnes.map(({ provider: one, message }) => (
            <div key={one.id}>
              <MenuHeading>{one.name}</MenuHeading>
              <div className="flex flex-col items-start gap-3 p-pad">
                <NoteError>{message}</NoteError>
                {props.onLoadEntries ? (
                  <Button
                    size="small"
                    onClick={() => {
                      props.onLoadEntries?.(one.id);
                      // The button goes away while it retries: keep the focus
                      // in the popup so Escape still closes it.
                      panelRef.current
                        ?.querySelector<HTMLElement>("[data-selector-search]")
                        ?.focus();
                    }}
                  >
                    Try again
                  </Button>
                ) : null}
              </div>
            </div>
          ))}
          {loading ? (
            <div className="flex justify-center p-6">
              <Loader label={`Loading the ${entryNoun.other}`} />
            </div>
          ) : null}
        </>
      );
  } else if (view.kind === "providers") {
    body = (
      <List kind="inset">
        {favourites ? (
          <Row
            data-selector-row=""
            data-selector-opens="favourites"
            leading={<FavouritesMark />}
            title="Favourites"
            description={countWords(favourites.length, entryNoun)}
            onClick={() => run({ kind: "show", view: { kind: "favourites" } })}
            end={<OpensEnd count={favourites.length} />}
          />
        ) : null}
        {providers.map((one) => {
          const chosenHere = props.chosen?.providerId === one.id;
          return (
            <Row
              key={one.id}
              data-selector-row=""
              data-selector-opens={`provider:${one.id}`}
              data-chosen={chosenHere ? "" : undefined}
              leading={<Mark>{one.mark}</Mark>}
              title={one.name}
              description={
                one.blocked
                  ? one.blocked.reason
                  : chosenHere
                    ? `Chosen: ${chosenName}`
                    : one.description
              }
              selected={chosenHere && !one.blocked}
              onClick={
                one.blocked
                  ? undefined
                  : () =>
                      run({
                        kind: "show",
                        view: { kind: "provider", providerId: one.id },
                      })
              }
              end={
                one.blocked ? (
                  one.blocked.actionLabel && one.blocked.onAction ? (
                    <Button size="small" onClick={one.blocked.onAction}>
                      {one.blocked.actionLabel}
                    </Button>
                  ) : undefined
                ) : (
                  <OpensEnd count={providerCount(one)} />
                )
              }
            />
          );
        })}
      </List>
    );
  } else if (view.kind === "favourites") {
    const groups = favouriteGroups(providers, favourites ?? []);
    body =
      groups.length > 0 ? (
        <EntryRows groups={groups} headed context={context} />
      ) : (
        <EmptyLine>No favourite {entryNoun.other} yet.</EmptyLine>
      );
  } else if (provider) {
    const list = provider.entryList;
    if (!list || list.state === "loading") {
      body = (
        <div className="flex justify-center p-6">
          <Loader label={`Loading the ${entryNoun.other}`} />
        </div>
      );
    } else if (list.state === "failed") {
      body = (
        <div className="flex flex-col items-start gap-3 p-pad">
          <NoteError>{list.message}</NoteError>
          {props.onLoadEntries ? (
            <Button
              size="small"
              onClick={() => {
                // The button goes while the list loads; keep the focus inside.
                panelRef.current
                  ?.querySelector<HTMLElement>("[data-selector-back]")
                  ?.focus();
                props.onLoadEntries?.(provider.id);
              }}
            >
              Try again
            </Button>
          ) : null}
        </div>
      );
    } else if (list.entries.length === 0) {
      body = <EmptyLine>No {entryNoun.other} here yet.</EmptyLine>;
    } else {
      body = (
        <EntryRows
          groups={[{ provider, entries: list.entries }]}
          context={context}
        />
      );
    }
  }

  const sentenceFoot =
    view.kind !== "providers" && props.onPreviewSentenceChange ? (
      <div className="flex flex-none items-end gap-2 border-t border-solid border-line p-2">
        <Field
          size="small"
          label="Preview sentence"
          value={props.previewSentence ?? ""}
          onValueChange={props.onPreviewSentenceChange}
          className="flex-1"
        />
        {props.previewSentenceDefault !== undefined ? (
          <Button
            kind="quiet"
            size="small"
            onClick={() =>
              props.onPreviewSentenceChange?.(
                props.previewSentenceDefault ?? "",
              )
            }
          >
            Reset
          </Button>
        ) : null}
      </div>
    ) : null;

  const byNameFoot =
    provider && !provider.blocked && props.onChooseByName ? (
      <ChooseByName
        key={provider.id}
        providerId={provider.id}
        props={props}
        run={run}
      />
    ) : null;

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" && closesOnEscape) {
      event.preventDefault();
      onClose();
      return;
    }
    const target = event.target as HTMLElement;
    // A text field keeps its own keys; only the search box hands Down to the rows.
    if (target instanceof HTMLInputElement) {
      const fromSearch = target.hasAttribute("data-selector-search");
      if (!(fromSearch && event.key === "ArrowDown")) return;
    }
    const rows = Array.from(
      panelRef.current?.querySelectorAll<HTMLElement>(rowSelector) ?? [],
    );
    // A control in a row counts as that row.
    const from = rows.findIndex((row) =>
      row.parentElement?.contains(document.activeElement),
    );
    const to = rowKeyTarget(
      rows.length,
      target instanceof HTMLInputElement ? -1 : from,
      event.key,
    );
    if (to === null) return;
    event.preventDefault();
    rows[to]?.focus();
    rows[to]?.scrollIntoView({ block: "nearest" });
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it moves the focus between the rows it holds
    <div
      ref={panelRef}
      className="flex min-h-[0] flex-1 flex-col"
      onKeyDown={onKeyDown}
    >
      {header}
      <div className="flex-none p-2">
        <Search
          data-selector-search=""
          aria-label={`Search all ${entryNoun.other}`}
          placeholder={`Search all ${entryNoun.other}`}
          value={state.query}
          onValueChange={(query) => run({ kind: "search", query })}
          autoFocus={autoFocusSearch}
        />
      </div>
      <div className="min-h-[0] flex-1 overflow-y-auto overscroll-contain">
        {body}
      </div>
      {sentenceFoot}
      {byNameFoot}
    </div>
  );
}

/** Where the popup goes: under the button or over it, and from which side. */
type Placement = { up: boolean; fromRight: boolean; room?: number };

/**
 * The selector for a voice, a model or anything else a provider offers. Closed,
 * it is a compact button with the provider's mark, the chosen name and the
 * provider. Open, it is a popup (a sheet from the bottom on a phone) that
 * first shows the providers, with Favourites on top and a search box over all
 * their entries; a provider opens its own list, with a way back. A row is
 * chosen with a press; its play, star and download controls do not choose it.
 */
export function Selector(props: SelectorProps) {
  const {
    label,
    id,
    providers,
    chosen,
    disabled,
    className,
    "aria-label": ariaLabel,
  } = props;
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  const phone = usePhone();
  // The sheet is placed outside any glass (which would hold a fixed layer in
  // its own box), in the nearest element that sets the scheme, density or
  // accent, so it keeps them.
  const [sheetHost, setSheetHost] = useState<HTMLElement | null>(null);
  useLayoutEffect(() => {
    if (phone) setSheetHost(themeHost(trigger.current));
  }, [phone]);
  const autoId = useId();
  const buttonId = id ?? autoId;
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<SelectorState>(closedSelector);
  const current = useRef(state);
  current.current = state;
  const [placement, setPlacement] = useState<Placement>({
    up: false,
    fromRight: false,
  });
  // The row to focus once a new view is drawn.
  const focusNext = useRef<string | null>(null);

  const callbacks: SelectorCallbacks = {
    onChoose: props.onChoose,
    onChooseByName: props.onChooseByName,
    onFavouriteToggle: props.onFavouriteToggle,
    onPreviewStart: props.onPreviewStart,
    onPreviewStop: props.onPreviewStop,
    onDownloadStart: props.onDownloadStart,
    onDownloadCancel: props.onDownloadCancel,
  };

  const run = (event: SelectorEvent) => {
    const before = current.current;
    const next = selectorStep(before, event, callbacks);
    if (event.kind === "show") {
      focusNext.current = "[data-chosen]";
    } else if (event.kind === "back") {
      const view = before.view;
      focusNext.current =
        view.kind === "provider"
          ? `[data-selector-opens="provider:${view.providerId}"]`
          : '[data-selector-opens="favourites"]';
    }
    current.current = next;
    setState(next);
    // A choice gives the focus back to the button.
    if (before.open && !next.open) trigger.current?.focus();
  };

  const close = (giveFocusBack: boolean) => {
    const next = { ...current.current, open: false };
    current.current = next;
    setState(next);
    if (giveFocusBack) trigger.current?.focus();
  };

  // After a new view, the focus goes to the row it names, or the first row.
  useEffect(() => {
    const selector = focusNext.current;
    focusNext.current = null;
    if (!selector || !panel.current) return;
    const rows = panel.current.querySelectorAll<HTMLElement>(rowSelector);
    const named = panel.current.querySelector<HTMLElement>(
      `${selector}[data-selector-row] > button:first-child`,
    );
    // A list still loading has no rows: the way back holds the focus, so it
    // stays in the popup (and Escape still closes it) when the rows arrive.
    const back = panel.current.querySelector<HTMLElement>(
      "[data-selector-back]",
    );
    (named ?? rows[0] ?? back)?.focus();
  }, [state.view]);

  // The host loads a provider's entries when they are first needed: its panel
  // is opened, or a search needs them all.
  const asked = useRef(new Set<string>());
  const searching = state.query.trim() !== "";
  useEffect(() => {
    if (!state.open) {
      asked.current.clear();
      return;
    }
    const load = props.onLoadEntries;
    if (!load) return;
    const view: SelectorView = state.view;
    const wanted = providers.filter(
      (one) =>
        !one.blocked &&
        one.entryList === undefined &&
        (searching ||
          view.kind === "favourites" ||
          (view.kind === "provider" && view.providerId === one.id)),
    );
    for (const one of wanted) {
      if (asked.current.has(one.id)) continue;
      asked.current.add(one.id);
      load(one.id);
    }
  }, [state.open, state.view, searching, providers, props.onLoadEntries]);

  // The popup goes over the button when there is more room there, and lines up
  // with its right edge when it would leave the window on the right.
  useLayoutEffect(() => {
    if (!state.open || phone) return;
    const button = trigger.current;
    const box = popup.current;
    if (!button || !box) return;
    // Measure fresh: drop the cap of the last open before reading the height.
    box.style.removeProperty("--selector-room");
    const anchor = button.getBoundingClientRect();
    const below = window.innerHeight - anchor.bottom;
    const above = anchor.top;
    const up = box.offsetHeight > below && above > below;
    // The popup may be no taller than the room on its side (less the gap and a
    // margin); the list scrolls, so the header, search and foot stay in view.
    const gap = 16;
    const room = Math.max(0, (up ? above : below) - gap);
    // React skips a style it thinks is unchanged, so set the new cap here too.
    box.style.setProperty("--selector-room", `${room}px`);
    setPlacement({
      up,
      fromRight: anchor.left + box.offsetWidth > window.innerWidth,
      room,
    });
  }, [state.open, phone]);

  // A press outside the popup closes it; the button itself toggles.
  useEffect(() => {
    if (!state.open || phone) return;
    const press = (event: PointerEvent) => {
      const target = event.target as Node;
      if (popup.current?.contains(target) || trigger.current?.contains(target))
        return;
      close(false);
    };
    document.addEventListener("pointerdown", press, true);
    return () => document.removeEventListener("pointerdown", press, true);
  });

  const context: RowContext = {
    query: state.query,
    chosen,
    favourites: props.favourites ?? [],
    previewing: props.previewing,
    callbacks,
    run,
  };

  const found = findEntry(providers, chosen);
  const chosenProvider = found?.provider;
  const chosenName = found?.entry?.name ?? chosen?.entryId;
  const open = state.open && !disabled;

  // Tell the host when the popup goes from open to closed, however it closed.
  const onCloseRef = useRef(props.onClose);
  onCloseRef.current = props.onClose;
  const wasOpen = useRef(false);
  useEffect(() => {
    if (wasOpen.current && !open) onCloseRef.current?.();
    wasOpen.current = open;
  }, [open]);

  const panelContent = (
    <Panel
      state={state}
      props={props}
      context={context}
      panelRef={panel}
      onClose={() => close(true)}
      closesOnEscape={!phone}
      autoFocusSearch={!phone}
    />
  );

  return (
    <div className={cx("flex w-full min-w-[0] flex-col gap-1", className)}>
      {label ? (
        <label htmlFor={buttonId} className="type-label text-text-2">
          {label}
        </label>
      ) : null}
      <div className="relative">
        <button
          ref={trigger}
          id={buttonId}
          type="button"
          aria-haspopup="dialog"
          aria-expanded={open}
          aria-label={ariaLabel}
          disabled={disabled}
          className={cx(
            frame,
            open
              ? "border-accent bg-control-hover"
              : "border-line bg-control hover:bg-control-hover",
          )}
          onClick={() => (open ? close(true) : run({ kind: "open" }))}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              if (!open) run({ kind: "open" });
            }
          }}
        >
          {chosenProvider ? <Mark small>{chosenProvider.mark}</Mark> : null}
          <span
            className={cx(
              "min-w-[0] flex-1 truncate",
              chosenName ? undefined : "text-text-3",
            )}
          >
            {chosenName ?? props.title}
          </span>
          {chosenProvider ? (
            <span className="truncate type-caption text-text-3">
              {chosenProvider.name}
            </span>
          ) : null}
          <span
            aria-hidden="true"
            className={cx(
              "flex shrink-0 [&>svg]:size-icon-sm!",
              "transition-[rotate,color] duration-fast ease-standard",
              disabled
                ? "text-text-3"
                : open
                  ? "rotate-180 text-text"
                  : "text-text-2",
            )}
          >
            <CaretDown />
          </span>
        </button>
        {phone ? null : (
          <AnimatePresence>
            {open ? (
              <motion.div
                key="popup"
                ref={popup}
                role="dialog"
                aria-label={props.title}
                initial={{ opacity: 0, y: still ? 0 : placement.up ? 4 : -4 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0 }}
                transition={{ duration: t.base, ease: t.ease }}
                className={cx(
                  "absolute z-50",
                  placement.up ? "bottom-full mb-1" : "top-full mt-1",
                  placement.fromRight ? "right-[0]" : "left-[0]",
                )}
                style={
                  placement.room === undefined
                    ? undefined
                    : ({
                        "--selector-room": `${placement.room}px`,
                      } as CSSProperties)
                }
              >
                <Glass
                  thick
                  className="flex h-[calc(var(--s-16)*9-var(--s-4))] max-h-[min(calc(100dvh-var(--s-8)),var(--selector-room,100dvh))] w-[calc(var(--s-16)*6+var(--s-3))] max-w-[calc(100vw-var(--s-8))] flex-col overflow-hidden"
                >
                  {panelContent}
                </Glass>
              </motion.div>
            ) : null}
          </AnimatePresence>
        )}
      </div>
      {phone && sheetHost
        ? createPortal(
            <div className="pointer-events-none fixed inset-[0px] z-50">
              <SheetLayer
                open={open}
                lower
                onDismiss={() => close(true)}
                className="pointer-events-auto"
              >
                <Sheet
                  lower
                  label={props.title}
                  className="h-[74%] p-[0px]! pt-3! [--sheet-gap:var(--s-1)]! [&>[data-sheet-scroll]]:flex-1"
                >
                  {panelContent}
                </Sheet>
              </SheetLayer>
            </div>,
            sheetHost,
          )
        : null}
    </div>
  );
}
