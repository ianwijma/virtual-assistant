import { Badged, Count } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Sheet, SheetLayer } from "../sheet/Sheet";
import type { TabArea } from "../tab-bar/TabBar";

export type AllAreasTileProps = {
  area: TabArea;
  /** The area is one of the four on the tab bar: the soft accent ground. */
  onBar?: boolean;
  /** The area is in the slot that is chosen (edit mode): a ring on its box. */
  chosen?: boolean;
  onChoose?: (area: TabArea) => void;
  className?: string;
};

// Hover, the ring on focus and the dim while pressed, on the icon box. The
// grounds are laid on solid on glass, as the box's own accent ground is.
const boxPlainHover = "group-hover:bg-control-hover!";
const boxAccentHover =
  "group-hover:[background:linear-gradient(color-mix(in_srgb,var(--accent)_22%,transparent),color-mix(in_srgb,var(--accent)_22%,transparent)),var(--glass-solid)]!";
const boxFocus =
  "group-focus-visible:outline-solid group-focus-visible:outline-focus group-focus-visible:outline-accent group-focus-visible:outline-offset-[var(--focus-gap)]";

/** One area as a button: the icon box over its word. */
export function AllAreasTile({
  area,
  onBar,
  chosen,
  onChoose,
  className,
}: AllAreasTileProps) {
  const box = (
    <IconBox
      large
      accent={onBar}
      selected={chosen}
      className={cx(onBar ? boxAccentHover : boxPlainHover, boxFocus)}
    >
      <Icon icon={area.icon} />
    </IconBox>
  );
  return (
    <button
      type="button"
      aria-pressed={chosen === undefined ? undefined : chosen}
      data-tile={area.key}
      onClick={() => onChoose?.(area)}
      className={cx(
        "group flex min-w-[0] cursor-pointer select-none flex-col items-center gap-1 border-0 bg-transparent p-[0px] text-center text-text outline-none",
        "transition-opacity duration-fast ease-standard active:opacity-70",
        className,
      )}
    >
      {area.count === undefined ? (
        box
      ) : (
        <Badged count badge={<Count value={area.count} />}>
          {box}
        </Badged>
      )}
      <span className="type-label max-w-full truncate">{area.label}</span>
    </button>
  );
}

export type AllAreasSheetProps = {
  /** Every area, in the order they are shown. */
  areas: TabArea[];
  /** The keys of the four areas that are on the tab bar. */
  barKeys: string[];
  /** Changing the tab bar: Done, no X, and the dimmed area does nothing. */
  editing?: boolean;
  /** The slot that is chosen (1 to 4); the title says "Slot N". */
  chosenSlot?: number;
  /** The key of the area in the chosen slot: its box has the ring. */
  chosenKey?: string;
  title?: string;
  /** The word of the button that starts changing the bar. */
  editLabel?: string;
  /** The word of the button that ends it. */
  doneLabel?: string;
  /** The title in edit mode: the slot that is chosen. */
  slotTitle?: (slot: number) => string;
  /** The X, a touch on the dimmed area and Esc, while browsing. */
  onClose?: () => void;
  onEdit?: () => void;
  onDone?: () => void;
  /** A touch on a tile: browsing opens the area, changing puts it in the slot. */
  onChoose?: (area: TabArea) => void;
  /**
   * False while the sheet closes: it stays until the closing motion has
   * ended, then takes itself away. Left out, it is open.
   */
  open?: boolean;
  /** Only drawn: no motion, no focus, no Esc. For examples that stay open. */
  still?: boolean;
  /** The button that was touched: the sheet grows out of it and shrinks back. */
  origin?: HTMLElement | null;
  className?: string;
};

/**
 * The sheet the All button opens on a narrow screen: every area as a tile, in
 * three columns, over the dimmed screen, floating just above the tab bar. It
 * fills its positioned parent, as `SheetLayer` does.
 */
export function AllAreasSheet({
  areas,
  barKeys,
  editing,
  chosenSlot,
  chosenKey,
  title = "All areas",
  editLabel = "Edit",
  doneLabel = "Done",
  slotTitle = (slot) => `Slot ${slot}`,
  onClose,
  onEdit,
  onDone,
  onChoose,
  open,
  still,
  origin,
  className,
}: AllAreasSheetProps) {
  const heading =
    editing && chosenSlot !== undefined ? slotTitle(chosenSlot) : title;
  return (
    <SheetLayer
      open={open}
      still={still}
      origin={origin}
      // The sheet floats 82 above the foot: the bar's 62, 12 below it and 8.
      className={cx("items-end! pb-[82px]!", className)}
      onDismiss={editing ? undefined : onClose}
    >
      <Sheet
        label={heading}
        onClose={editing ? undefined : onClose}
        className="[--sheet-gap:var(--s-2)]! p-3!"
        title={
          <span className="flex min-w-[0] flex-1 items-center gap-2">
            <span className="type-heading min-w-[0] flex-1 truncate">
              {heading}
            </span>
            <Button
              kind="quiet"
              size="small"
              onClick={editing ? onDone : onEdit}
            >
              {editing ? doneLabel : editLabel}
            </Button>
          </span>
        }
      >
        <div className="grid grid-cols-3 gap-x-2 gap-y-3 pt-2">
          {areas.map((area) => (
            <AllAreasTile
              key={area.key}
              area={area}
              onBar={barKeys.includes(area.key)}
              chosen={editing ? area.key === chosenKey : undefined}
              onChoose={onChoose}
            />
          ))}
        </div>
      </Sheet>
    </SheetLayer>
  );
}
