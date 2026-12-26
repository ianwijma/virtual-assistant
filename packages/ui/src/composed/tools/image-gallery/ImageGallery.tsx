import {
  ArrowUp,
  Check,
  CloudArrowUp,
  Plus,
  Trash,
  Warning,
  X,
} from "@heem/assets/icons";
import {
  type ButtonHTMLAttributes,
  type CSSProperties,
  type DragEvent,
  type HTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  type Ref,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { EmptyLine } from "../../../core/label/Label";
import { Link } from "../../../core/link/Link";
import { Menu, MenuItem } from "../../../core/menu/Menu";
import { Bar } from "../../../core/progress/Progress";
import { RowMain, rowBase } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { stripParts } from "./gallery";
import { liftedScale, liftedTurn, usePictureMove } from "./usePictureMove";

/** One picture of a gallery: where it is, and its name for a screen reader. */
export type GalleryImage = {
  key: string;
  /** The address of the picture. It fills the 4:3 tile, scaled and cropped with its centre kept. */
  src: string;
  name: string;
};

/** A picture on its way in, or one that did not get in. */
export type GalleryUpload = {
  key: string;
  status: "adding" | "failed";
  /** How far it is, in percent, while it is being added. */
  progress?: number;
  /** A look at the picture while it is added; the tile is dimmed over it. */
  src?: string;
};

/** The menu of a held picture: which one, and where it opens inside the grid, in pixels. */
export type GalleryMenu = { pictureKey: string; top: number; left: number };

const sentenceEmpty =
  "No pictures yet. Add some, and the devices that use this gallery will show them.";

// The picture as a background: scaled and cropped to fill, the centre kept.
function ground(src: string | undefined): CSSProperties | undefined {
  return src
    ? {
        backgroundImage: `url(${JSON.stringify(src)})`,
        backgroundSize: "cover",
        backgroundPosition: "center",
      }
    : undefined;
}

// A picture: always 4:3, the small corner, a hairline inside.
const tile =
  "relative aspect-[4/3] min-w-[0] overflow-hidden rounded-sm [box-shadow:inset_0_0_0_1px_var(--line)]";

const ring =
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent";

// The chosen picture: an accent edge outside, and a small mark on its corner.
const chosenEdge =
  "outline-solid! outline-[length:var(--s-1)]! outline-accent! outline-offset-0!";

// The lifted picture: over everything, turned, with an accent edge.
const liftedLook =
  "pointer-events-none fixed z-50 overflow-hidden rounded-sm bg-accent shadow-sheet outline-solid outline-[length:var(--s-1)] outline-accent outline-offset-[calc(var(--s-1)/2)]";

export type GalleryPictureProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children" | "onClick"
> & {
  src: string;
  name: string;
  /** The chosen picture has an accent edge and a mark at its corner. */
  chosen?: boolean;
  onPress?: () => void;
  /** Shows the small remove button on the corner, when pointed at or focused. */
  onRemove?: () => void;
  /** It can be dragged to another place. */
  movable?: boolean;
  /** Its picture is lifted: the tile is the dashed place it lands on. */
  landing?: boolean;
  ref?: Ref<HTMLDivElement>;
};

/** A picture of a gallery. */
export function GalleryPicture({
  src,
  name,
  chosen,
  onPress,
  onRemove,
  movable,
  landing,
  onKeyDown,
  className,
  style,
  ...rest
}: GalleryPictureProps) {
  const keys = (event: KeyboardEvent<HTMLDivElement>) => {
    onKeyDown?.(event);
    if (event.defaultPrevented || event.target !== event.currentTarget) return;
    if (onPress && (event.key === "Enter" || event.key === " ")) {
      event.preventDefault();
      onPress();
    }
    if (onRemove && event.key === "Delete") onRemove();
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the role is a button only when a press is wired, else a labelled group that Delete reaches.
    // biome-ignore lint/a11y/useAriaPropsSupportedByRole: the label is on a group or a button, both of which take it.
    <div
      role={onPress ? "button" : "group"}
      aria-label={name}
      tabIndex={0}
      className={cx(
        tile,
        movable && "select-none [-webkit-touch-callout:none]",
        landing
          ? "cursor-grabbing border-2 border-accent border-dashed bg-accent-soft outline-none [box-shadow:none]"
          : cx(
              "group bg-accent",
              movable ? "cursor-grab" : "cursor-pointer",
              "[transition:box-shadow_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring)]",
              "hover:[box-shadow:inset_0_0_0_1px_var(--line),var(--shadow-1)]",
              "active:scale-[.98] motion-reduce:active:scale-100 in-[.reduced-motion]:active:scale-100",
              ring,
              chosen && chosenEdge,
            ),
        className,
      )}
      style={{ ...(landing ? undefined : ground(src)), ...style }}
      onClick={onPress}
      onKeyDown={keys}
      {...rest}
    >
      {chosen && !landing ? (
        <span className="absolute top-1 left-1 grid size-5 place-items-center rounded-full bg-accent text-on-accent [&>svg]:size-icon-sm!">
          <Check aria-hidden="true" />
        </span>
      ) : null}
      {onRemove && !landing ? (
        <button
          type="button"
          aria-label={`Remove ${name}`}
          onClick={(event) => {
            event.stopPropagation();
            onRemove();
          }}
          className={cx(
            "absolute top-1 right-1 grid size-6 cursor-pointer place-items-center rounded-full border-0 bg-glass-solid p-[0px] text-text opacity-0 shadow-control",
            "transition-opacity duration-fast ease-standard",
            "group-hover:opacity-100 group-focus-within:opacity-100",
            "hover:bg-[color-mix(in_srgb,var(--danger)_10%,var(--glass-solid))] hover:text-danger",
            "[@media(hover:none)]:hidden [&>svg]:size-icon-sm!",
            ring,
          )}
        >
          <X aria-hidden="true" />
        </button>
      ) : null}
    </div>
  );
}

export type GalleryAddTileProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "children"
> & {
  /** Files are being dragged over the grid: the tile turns to the accent. */
  dropping?: boolean;
  onFilesAdd?: (files: File[]) => void;
};

/** The add tile: always the last tile of the grid. A press opens the file picker. */
export function GalleryAddTile({
  dropping,
  onFilesAdd,
  className,
  ...rest
}: GalleryAddTileProps) {
  const picker = useRef<HTMLInputElement>(null);
  return (
    <>
      <button
        type="button"
        onClick={() => picker.current?.click()}
        className={cx(
          tile,
          "flex cursor-pointer flex-col items-center justify-center gap-1 type-label",
          "[transition:background_var(--t-fast)_var(--ease),color_var(--t-fast)_var(--ease)]",
          "[&>svg]:size-icon!",
          dropping
            ? "border-2 border-accent border-dashed bg-accent-soft text-accent-text [box-shadow:none]"
            : "border border-text-3 border-dashed bg-control text-text-2 [box-shadow:none] hover:bg-control-hover hover:text-text",
          ring,
          className,
        )}
        {...rest}
      >
        {dropping ? (
          <CloudArrowUp aria-hidden="true" />
        ) : (
          <Plus aria-hidden="true" />
        )}
        <span>{dropping ? "Drop to add" : "Add"}</span>
      </button>
      <input
        ref={picker}
        type="file"
        accept="image/*"
        multiple
        tabIndex={-1}
        aria-hidden="true"
        className="hidden"
        onChange={(event) => {
          const files = Array.from(event.target.files ?? []);
          event.target.value = "";
          if (files.length > 0) onFilesAdd?.(files);
        }}
      />
    </>
  );
}

export type GalleryUploadTileProps = HTMLAttributes<HTMLDivElement> & {
  /** How far it is, in percent. */
  progress: number;
  src?: string;
};

/** A picture being added: dimmed, with the word "Adding" and the thin line filling. */
export function GalleryUploadTile({
  progress,
  src,
  className,
  style,
  ...rest
}: GalleryUploadTileProps) {
  return (
    <div
      className={cx(tile, "bg-accent", className)}
      style={{ ...ground(src), ...style }}
      {...rest}
    >
      <div className="absolute inset-[0px] z-[1] bg-[color-mix(in_srgb,var(--bg)_55%,transparent)]" />
      <div className="absolute right-2 bottom-2 left-2 z-[2] flex flex-col gap-1 type-caption text-text">
        <span>Adding</span>
        <Bar thin value={progress} label="Adding the picture" />
      </div>
    </div>
  );
}

export type GalleryFailedTileProps = HTMLAttributes<HTMLDivElement> & {
  onTryAgain?: () => void;
};

/** A picture that did not get in: it stays as a tile, with Try again. */
export function GalleryFailedTile({
  onTryAgain,
  className,
  ...rest
}: GalleryFailedTileProps) {
  return (
    <div
      className={cx(
        tile,
        "bg-surface-2 [box-shadow:inset_0_0_0_1px_color-mix(in_srgb,var(--danger)_40%,var(--line))]!",
        className,
      )}
      {...rest}
    >
      <div className="absolute inset-[0px] flex flex-col items-center justify-center gap-1 p-2 text-center type-caption text-text-2">
        <Warning aria-hidden="true" className="size-icon! text-danger" />
        <span>Could not add it</span>
        <Link onClick={onTryAgain}>Try again</Link>
      </div>
    </div>
  );
}

// The menu of a held picture. It is fixed to the viewport, so the scrolling grid
// does not clip it, and it is moved back inside the viewport once measured.
function HeldMenu({
  anchor,
  menu,
  onClose,
  children,
}: {
  anchor: RefObject<HTMLDivElement | null>;
  menu: GalleryMenu;
  onClose: () => void;
  children: ReactNode;
}) {
  const sheet = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = sheet.current;
    // On the first render the grid's ref is not set yet; its box is the menu's parent.
    const box = (anchor.current ?? el?.parentElement)?.getBoundingClientRect();
    if (!el || !box) return;
    const edge = 8;
    const left = Math.min(
      Math.max(edge, box.left + menu.left),
      window.innerWidth - el.offsetWidth - edge,
    );
    const top = Math.min(
      Math.max(edge, box.top + menu.top),
      window.innerHeight - el.offsetHeight - edge,
    );
    el.style.left = `${Math.max(edge, left)}px`;
    el.style.top = `${Math.max(edge, top)}px`;
  }, [anchor, menu.left, menu.top]);
  return (
    <Menu
      ref={sheet}
      label="Picture"
      autoFocus="list"
      onClose={onClose}
      // Over a page's save bar (4).
      className="fixed z-[5] w-[calc(var(--s-16)*3)]"
    >
      {children}
    </Menu>
  );
}

export type ImageGalleryProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children"
> & {
  pictures: GalleryImage[];
  /** Pictures on their way in or failed: tiles after the pictures, before the add tile. */
  uploads?: GalleryUpload[];
  /** The chosen picture, with the accent edge and mark. */
  chosenKey?: string;
  /** Files were added: by the add tile, or dropped on the grid. */
  onFilesAdd?: (files: File[]) => void;
  /** Removing asks no question; the page then offers Undo in `note`. */
  onPictureRemove?: (key: string) => void;
  onPictureMoveFirst?: (key: string) => void;
  /**
   * The pictures were put in another order: the keys of `pictures`, first to
   * last. With it a picture is dragged with the mouse, by holding and moving a
   * finger, and with Space and the arrows. Without it no picture moves.
   */
  onPicturesReorder?: (keys: string[]) => void;
  onUploadRetry?: (key: string) => void;
  /**
   * The menu of a held picture, on touch: it opens when the finger lets go
   * without having moved. The page holds it open or shut.
   */
  menu?: GalleryMenu | null;
  onMenuChange?: (menu: GalleryMenu | null) => void;
  /** One line under the grid, such as "Picture removed.", with Undo. */
  note?: ReactNode;
  onUndo?: () => void;
  /** With many pictures: a fixed height that scrolls inside. */
  scroll?: boolean;
  /** A fixed number of columns, instead of as many as fit. */
  columns?: number;
  /** The sentence beside the add tile of an empty gallery. */
  emptyText?: ReactNode;
  /** Shows the drop target: files are over the grid. */
  dropping?: boolean;
};

/**
 * The pictures of a gallery in a grid of 4:3 tiles, with the add tile as the
 * last one. An empty gallery shows the add tile alone with one sentence.
 */
export function ImageGallery({
  pictures,
  uploads = [],
  chosenKey,
  onFilesAdd,
  onPictureRemove,
  onPictureMoveFirst,
  onPicturesReorder,
  onUploadRetry,
  menu,
  onMenuChange,
  note,
  onUndo,
  scroll,
  columns,
  emptyText = sentenceEmpty,
  dropping,
  className,
  ...rest
}: ImageGalleryProps) {
  const [dragging, setDragging] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const isDropTarget = dropping ?? dragging;
  const empty = pictures.length === 0 && uploads.length === 0;

  const drag = (event: DragEvent<HTMLDivElement>) => {
    if (!onFilesAdd || !event.dataTransfer.types.includes("Files")) return;
    event.preventDefault();
    setDragging(event.type !== "dragleave");
  };
  const drop = (event: DragEvent<HTMLDivElement>) => {
    if (!onFilesAdd) return;
    event.preventDefault();
    setDragging(false);
    const files = Array.from(event.dataTransfer.files);
    if (files.length > 0) onFilesAdd(files);
  };

  const hold = (key: string, at: { clientX: number; clientY: number }) => {
    const box = anchor.current?.getBoundingClientRect();
    if (!box) return;
    onMenuChange?.({
      pictureKey: key,
      top: at.clientY - box.top,
      left: at.clientX - box.left,
    });
  };

  const movable = onPicturesReorder !== undefined;
  const howToMove = useId();
  const { lift, spoken, overlay, reduced, tileProps } = usePictureMove({
    anchor,
    shown: !empty,
    pictures,
    onReorder: onPicturesReorder,
    onHold: onMenuChange ? hold : undefined,
  });
  const liftedPicture = pictures.find((picture) => picture.key === lift?.key);
  // A picture that is lifted takes the menu of another one away.
  const isLifted = lift !== null;
  useEffect(() => {
    if (isLifted && menu) onMenuChange?.(null);
  }, [isLifted]);
  // While a picture is lifted the tiles are placed by `order`: these come last.
  const afterPictures = lift ? { order: pictures.length } : undefined;

  const add = (
    <GalleryAddTile
      dropping={isDropTarget}
      onFilesAdd={onFilesAdd}
      style={afterPictures}
    />
  );

  // The removal line with Undo: also for a gallery that is now empty.
  const noteLine = note ? (
    <div
      role="status"
      className="flex min-h-control-sm items-center gap-2 type-label text-text-2"
    >
      <span>{note}</span>
      {onUndo ? (
        <Button kind="quiet" size="small" onClick={onUndo}>
          Undo
        </Button>
      ) : null}
    </div>
  ) : null;

  if (empty) {
    return (
      // biome-ignore lint/a11y/noStaticElementInteractions: a drop target; the add tile is the keyboard way in.
      <div
        role="presentation"
        className={cx("@container min-w-[0]", className)}
        onDragOver={drag}
        onDragLeave={drag}
        onDrop={drop}
        {...rest}
      >
        <div className="flex min-w-[0] flex-row items-center gap-4 px-pad py-3 @max-[420px]:flex-col @max-[420px]:items-start">
          <GalleryAddTile
            dropping={isDropTarget}
            onFilesAdd={onFilesAdd}
            className="w-[calc(var(--s-16)*2)] flex-none"
          />
          <EmptyLine className="p-[0px]!">{emptyText}</EmptyLine>
        </div>
        {note ? <div className="px-pad pb-3">{noteLine}</div> : null}
      </div>
    );
  }

  const grid = (
    <div ref={anchor} className="relative">
      <div
        className={cx(
          "grid min-w-[0] gap-2",
          "[--gal-min:calc(var(--s-16)*2)] in-[.compact]:[--gal-min:calc(var(--s-16)*2-var(--s-4))]",
          "[grid-template-columns:repeat(auto-fill,minmax(var(--gal-min),1fr))]",
        )}
        style={
          columns
            ? { gridTemplateColumns: `repeat(${columns},1fr)` }
            : undefined
        }
      >
        {pictures.map((picture) => (
          <GalleryPicture
            key={picture.key}
            src={picture.src}
            name={picture.name}
            chosen={
              picture.key === chosenKey || picture.key === menu?.pictureKey
            }
            onRemove={
              onPictureRemove ? () => onPictureRemove(picture.key) : undefined
            }
            onContextMenu={
              onMenuChange || movable
                ? (event) => event.preventDefault()
                : undefined
            }
            movable={movable}
            landing={picture.key === lift?.key}
            aria-describedby={movable ? howToMove : undefined}
            {...tileProps(picture.key)}
          />
        ))}
        {uploads.map((upload) =>
          upload.status === "adding" ? (
            <GalleryUploadTile
              key={upload.key}
              progress={upload.progress ?? 0}
              src={upload.src}
              style={afterPictures}
            />
          ) : (
            <GalleryFailedTile
              key={upload.key}
              style={afterPictures}
              onTryAgain={
                onUploadRetry ? () => onUploadRetry(upload.key) : undefined
              }
            />
          ),
        )}
        {add}
      </div>
      {movable ? (
        <>
          <span id={howToMove} className="hidden">
            Space picks it up to move it.
          </span>
          <span role="status" aria-live="assertive" className="sr-only">
            {spoken}
          </span>
        </>
      ) : null}
      {lift && liftedPicture
        ? // Outside the page's boxes, so none of them cuts it off.
          createPortal(
            <div
              ref={overlay}
              aria-hidden="true"
              className={cx(
                liftedLook,
                lift.by === "keys" &&
                  !reduced &&
                  "[transition:left_var(--t-base)_var(--ease),top_var(--t-base)_var(--ease)]",
              )}
              style={{
                ...ground(liftedPicture.src),
                width: lift.width,
                height: lift.height,
                scale: liftedScale,
                rotate: reduced ? undefined : liftedTurn,
              }}
            />,
            document.body,
          )
        : null}
      {menu ? (
        <HeldMenu
          anchor={anchor}
          menu={menu}
          onClose={() => onMenuChange?.(null)}
        >
          {onPictureMoveFirst ? (
            <MenuItem
              icon={<ArrowUp />}
              onClick={() => {
                onPictureMoveFirst(menu.pictureKey);
                onMenuChange?.(null);
              }}
            >
              Move first
            </MenuItem>
          ) : null}
          <MenuItem
            danger
            icon={<Trash />}
            onClick={() => {
              onPictureRemove?.(menu.pictureKey);
              onMenuChange?.(null);
            }}
          >
            Remove
          </MenuItem>
        </HeldMenu>
      ) : null}
    </div>
  );

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: a drop target; the add tile is the keyboard way in.
    <div
      role="presentation"
      className={cx("flex min-w-[0] flex-col gap-2 px-pad py-3", className)}
      onDragOver={drag}
      onDragLeave={drag}
      onDrop={drop}
      {...rest}
    >
      {scroll ? (
        <div className="max-h-[calc(var(--s-16)*5)] overflow-y-auto pr-1 [scrollbar-width:thin] in-[.compact]:max-h-[calc(var(--s-16)*4)]">
          {grid}
        </div>
      ) : (
        grid
      )}
      {noteLine}
    </div>
  );
}

export type GalleryStripProps = HTMLAttributes<HTMLDivElement> & {
  /** All the pictures of the gallery; the strip shows the first five. */
  pictures: GalleryImage[];
};

/** The small row of pictures on a device's page: five at most, then "+12". */
export function GalleryStrip({
  pictures,
  className,
  ...rest
}: GalleryStripProps) {
  const { shown, more } = stripParts(pictures.length);
  const size = "w-[calc(var(--s-12)+var(--s-2))] in-[.compact]:w-12 flex-none";
  return (
    <div className={cx("flex min-w-[0] flex-wrap gap-1", className)} {...rest}>
      {pictures.slice(0, shown).map((picture) => (
        <div
          key={picture.key}
          role="img"
          aria-label={picture.name}
          className={cx(tile, size, "rounded-xs bg-accent")}
          style={ground(picture.src)}
        />
      ))}
      {more > 0 ? (
        <div
          className={cx(
            tile,
            size,
            "grid place-items-center rounded-xs bg-control type-label text-text-2 [box-shadow:none] [font-weight:600]",
          )}
        >
          +{more}
        </div>
      ) : null}
    </div>
  );
}

export type GalleryListItemProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "title"
> & {
  /** The first picture of the gallery, as its cover. */
  cover?: string;
  name: string;
  /** The second line: how many pictures, or "Not used yet". */
  description: string;
  /** The devices that use it, as chips: "All devices", or "Kitchen tablet", "+2". */
  usedBy?: string[];
  selected?: boolean;
  onPress?: () => void;
};

/** A gallery as a row of the list column: cover, name, count, and the devices that use it. */
export function GalleryListItem({
  cover,
  name,
  description,
  usedBy = [],
  selected,
  onPress,
  className,
  ...rest
}: GalleryListItemProps) {
  return (
    <div
      className={cx(
        rowBase,
        "cursor-pointer px-3 py-2 hover:bg-control-hover active:bg-[color-mix(in_srgb,var(--text)_16%,transparent)]",
        selected && "bg-accent-soft",
        className,
      )}
      {...rest}
    >
      <RowMain
        touchable
        selected={selected}
        onClick={onPress}
        className="items-start! rounded-[inherit]"
      >
        <span
          aria-hidden="true"
          className={cx(
            tile,
            "mt-[calc(var(--s-1)/2)] w-12 flex-none rounded-xs bg-accent",
          )}
          style={ground(cover)}
        />
        <span className="flex min-w-[0] flex-1 flex-col">
          <span className="type-body-strong overflow-hidden text-ellipsis whitespace-nowrap">
            {name}
          </span>
          <span className="type-label overflow-hidden text-ellipsis whitespace-nowrap text-text-2">
            {description}
          </span>
          {usedBy.length > 0 ? (
            <span className="flex min-w-[0] flex-wrap gap-1 pt-1">
              {usedBy.map((device) => (
                <Chip
                  key={device}
                  className="max-w-full overflow-hidden text-ellipsis"
                >
                  {device}
                </Chip>
              ))}
            </span>
          ) : null}
        </span>
      </RowMain>
    </div>
  );
}
