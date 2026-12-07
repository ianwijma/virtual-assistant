import {
  ArrowSquareOut,
  ArrowUp,
  Check,
  Clipboard as ClipboardIcon,
  CloudSlash,
  Copy,
  FloppyDisk,
  Image as ImageIcon,
  Link as LinkIcon,
  Lock,
  type Icon as PhosphorIcon,
  PushPin,
  Trash,
} from "@heem/assets/icons";
import { Fragment, type ReactNode } from "react";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Field } from "../../../core/field/Field";
import { Icon } from "../../../core/icon/Icon";
import { EmptyLine } from "../../../core/label/Label";
import { List, Row, RowTime } from "../../../core/row/Row";
import { cx, useControlled } from "../../../core/shared/hooks";

/** What was copied. A hidden item came from a password manager. */
export type ClipboardKind = "text" | "link" | "code" | "image" | "hidden";

/** A pointer state drawn as a still (see the README, "Pointer states as stills"). */
export type ClipboardRowState = "hover" | "active" | "focus";

const kindIcons: Record<Exclude<ClipboardKind, "image">, PhosphorIcon> = {
  text: ClipboardIcon,
  code: ClipboardIcon,
  link: LinkIcon,
  hidden: Lock,
};

// The page's thumbnails and picture: soft token gradients, no file.
const thumbA =
  "[background:radial-gradient(circle_at_30%_30%,color-mix(in_srgb,var(--warning)_50%,transparent)_0_14%,transparent_15%),linear-gradient(160deg,color-mix(in_srgb,var(--accent-2)_55%,var(--surface-2)),color-mix(in_srgb,var(--accent)_40%,var(--surface-2))_60%,color-mix(in_srgb,var(--success)_35%,var(--surface-2)))]";
const thumbB =
  "[background:radial-gradient(circle_at_70%_28%,color-mix(in_srgb,var(--accent-2)_60%,transparent)_0_16%,transparent_17%),linear-gradient(200deg,color-mix(in_srgb,var(--accent)_45%,var(--surface-2)),color-mix(in_srgb,var(--warning)_28%,var(--surface-2)))]";
const pictureGround =
  "[background:radial-gradient(circle_at_26%_30%,color-mix(in_srgb,var(--warning)_50%,transparent)_0_11%,transparent_12%),radial-gradient(ellipse_at_70%_112%,color-mix(in_srgb,var(--success)_45%,transparent)_0_46%,transparent_47%),linear-gradient(165deg,color-mix(in_srgb,var(--accent-2)_55%,var(--surface-2)),color-mix(in_srgb,var(--accent)_38%,var(--surface-2)))]";

/** The small picture of an image item, in a row. */
function Thumb({
  small,
  variant,
  imageSrc,
}: {
  small?: boolean;
  variant: "a" | "b";
  imageSrc?: string;
}) {
  const frame = cx(
    "flex-none border border-line border-solid",
    small ? "size-control-sm rounded-xs" : "size-control rounded-sm",
  );
  if (imageSrc)
    return (
      <img
        src={imageSrc}
        alt=""
        aria-hidden="true"
        className={cx(frame, "object-cover")}
      />
    );
  return (
    <span
      aria-hidden="true"
      className={cx(frame, variant === "a" ? thumbA : thumbB)}
    />
  );
}

/** The pin mark: a small pin in the quiet colour. */
function PinMark() {
  return (
    <PushPin
      weight="regular"
      role="img"
      aria-label="Pinned"
      className="block size-4! flex-none text-text-2"
    />
  );
}

/** The success chip that stands for a moment after a touch or Enter. */
function CopiedChip() {
  return (
    <Chip kind="success">
      <span className="flex">
        <Check weight="regular" aria-hidden="true" className="size-3!" />
      </span>
      Copied
    </Chip>
  );
}

/** "Waiting to send", with the crossed cloud: the second line of a change that has not left. */
function WaitingMark({ className }: { className?: string }) {
  return (
    <span
      className={cx("flex items-center gap-1 whitespace-nowrap", className)}
    >
      <CloudSlash weight="regular" aria-hidden="true" className="size-3!" />
      Waiting to send
    </span>
  );
}

export type ClipboardSourceProps = {
  /** The small icon of the device, such as `DeviceMobile`. Left out for this device. */
  icon?: PhosphorIcon;
  /** The name of the device. */
  children: ReactNode;
};

/** A device's name with its small icon before it: an item from another device. */
export function ClipboardSource({
  icon: Glyph,
  children,
}: ClipboardSourceProps) {
  return (
    <span className="inline-flex items-center gap-1 align-top">
      {Glyph ? (
        <Glyph weight="regular" aria-hidden="true" className="size-3!" />
      ) : null}
      {children}
    </span>
  );
}

export type ClipboardRowProps = {
  kind: ClipboardKind;
  /** The first line of what was copied. A hidden item shows no words. */
  title: string;
  /** Where it was copied: "Sam’s phone", "This phone". */
  device?: string;
  /** The device's small icon, for an item from another device. */
  deviceIcon?: PhosphorIcon;
  /** When it was copied: "14 min ago" in two lines, "4 m" in one. */
  when?: string;
  /** A pin at the end. */
  pinned?: boolean;
  /** The success chip, for a moment after a touch or Enter. */
  copied?: boolean;
  /** A change waiting to be sent: the second line says it. */
  waiting?: boolean;
  /** The highlighted row. */
  selected?: boolean;
  /** The launcher's one-line row: the device beside the title, the time at the end. */
  inline?: boolean;
  /** The small picture of an image item: a URL. Without one, a soft stand-in is drawn. */
  imageSrc?: string;
  /** Which of the two soft stand-ins an image item without `imageSrc` has. */
  thumbnail?: "a" | "b";
  /** For a still of the pointer: drawn as pointed at, pressed or focused. */
  state?: ClipboardRowState;
  /** A touch or Enter: copies the item. */
  onChoose?: () => void;
  className?: string;
};

/**
 * One copied item in a list: the icon of its kind (a small picture for an
 * image), its first words, and where and when it was copied. A phone's row
 * has two lines; the launcher's has one.
 */
export function ClipboardRow({
  kind,
  title,
  device,
  deviceIcon,
  when,
  pinned,
  copied,
  waiting,
  selected,
  inline,
  imageSrc,
  thumbnail = "a",
  state,
  onChoose,
  className,
}: ClipboardRowProps) {
  const source = device ? (
    deviceIcon ? (
      <ClipboardSource icon={deviceIcon}>{device}</ClipboardSource>
    ) : (
      device
    )
  ) : null;
  let second: ReactNode;
  if (waiting) second = <WaitingMark />;
  else if (inline) second = source;
  else
    second =
      source || when ? (
        <>
          {source}
          {source && when ? " · " : null}
          {when}
        </>
      ) : null;

  const showTime = inline && when && !copied;
  const end =
    pinned || copied || showTime ? (
      <>
        {pinned ? <PinMark /> : null}
        {copied ? <CopiedChip /> : null}
        {showTime ? <RowTime>{when}</RowTime> : null}
      </>
    ) : undefined;

  let words: ReactNode = title;
  if (kind === "hidden")
    words = <span className="tracking-[.15em] text-text-2">Hidden</span>;
  else if (kind === "code")
    words = (
      <span
        className={cx("type-mono", second && !inline && "[font-weight:600]!")}
      >
        {title}
      </span>
    );

  return (
    <Row
      inline={inline}
      selected={selected}
      data-state={state}
      onClick={() => onChoose?.()}
      leading={
        kind === "image" ? (
          <Thumb small={inline} variant={thumbnail} imageSrc={imageSrc} />
        ) : (
          <Icon icon={kindIcons[kind]} />
        )
      }
      title={words}
      description={second || undefined}
      end={end}
      className={cx(
        !inline && "min-h-[calc(var(--row-h)+var(--s-2))]!",
        className,
      )}
    />
  );
}

export type ClipboardRowListProps = {
  /** The rows. */
  children: ReactNode;
  /** The launcher's list has no lines and round rows. */
  inset?: boolean;
  className?: string;
};

/** The column of clipboard rows: hairlines on a plain surface, round rows in the launcher. */
export function ClipboardRowList({
  children,
  inset,
  className,
}: ClipboardRowListProps) {
  return (
    <List kind={inset ? "inset" : "plain"} className={className}>
      {children}
    </List>
  );
}

/** The soft picture of an image item, the shape of the picture, in the preview and the sheet. */
function Picture({ imageSrc }: { imageSrc?: string }) {
  if (imageSrc)
    return (
      <img
        src={imageSrc}
        alt="What was copied"
        className="aspect-[3/2] max-h-[calc(var(--s-16)*3)] w-full rounded-md border border-line border-solid bg-surface-2 object-contain"
      />
    );
  return (
    <div
      role="img"
      aria-label="The copied image"
      className={cx(
        "aspect-[3/2] max-h-[calc(var(--s-16)*3)] w-full rounded-md border border-line border-solid",
        pictureGround,
      )}
    />
  );
}

type HiddenFieldProps = {
  text: string;
  /** Show lasts while the item is open. */
  shown?: boolean;
  onShownChange?: (shown: boolean) => void;
};

/**
 * A secret in a read-only field: dots, with Show and Hide at the end. The
 * core field has no Show and Hide for a read-only value, so this one draws
 * the same dashed frame.
 */
function HiddenField({ text, shown, onShownChange }: HiddenFieldProps) {
  const [open, setOpen] = useControlled(shown, false, onShownChange);
  return (
    <div className="flex h-control w-full min-w-[0] items-center gap-2 rounded-md border border-line border-dashed bg-transparent px-3 type-body text-text">
      <span
        className={cx(
          "min-w-[0] flex-1 overflow-hidden text-ellipsis whitespace-nowrap",
          !open && "tracking-[.15em]",
        )}
      >
        {open ? text : "••••••••••"}
      </span>
      <Button
        kind="quiet"
        size="small"
        className="-mr-2"
        aria-pressed={open}
        onClick={() => setOpen(!open)}
      >
        {open ? "Hide" : "Show"}
      </Button>
    </div>
  );
}

// The core read-only field, grown to its words: no least height of two lines.
const fieldFit = "[&>div]:min-h-[0]! [&_textarea]:min-h-[0]!";
const fieldMono =
  "[&_textarea]:type-mono! [&_textarea]:[overflow-wrap:anywhere]";
// The sheet's field shows six lines and then scrolls inside.
const fieldSheet =
  "[&>div]:max-h-[calc(6lh+var(--s-3)*2+2px)] [&_textarea]:max-h-[6lh]!";

type ContentProps = {
  kind: ClipboardKind;
  /** The words, the address, the code or the secret. An image has none. */
  text?: string;
  /** The image itself, a URL. */
  imageSrc?: string;
  /** The clipboard entry's id: each entry opens with its secret masked. */
  entryId: string;
  /** The sheet's field has a copy button and shows six lines. */
  sheet?: boolean;
  copyable?: boolean;
  shown?: boolean;
  onShownChange?: (shown: boolean) => void;
};

/** The whole content of the item: a read-only field, the picture, or the hidden field. */
function Content({
  kind,
  text = "",
  imageSrc,
  entryId,
  sheet,
  copyable,
  shown,
  onShownChange,
}: ContentProps) {
  if (kind === "image") return <Picture imageSrc={imageSrc} />;
  if (kind === "hidden")
    return (
      <HiddenField
        key={entryId}
        text={text}
        shown={shown}
        onShownChange={onShownChange}
      />
    );
  return (
    <Field
      multiline
      readOnly
      copyable={copyable}
      aria-label="Copied content"
      value={text}
      className={cx(
        fieldFit,
        kind !== "text" && fieldMono,
        sheet && fieldSheet,
      )}
    />
  );
}

export type ClipboardFact = {
  /** The small name: "Copied on", "When", "Size". */
  term: string;
  detail: ReactNode;
};

export type ClipboardPreviewProps = {
  /** The clipboard entry's id. A hidden entry opens masked each time this changes. */
  entryId: string;
  kind: ClipboardKind;
  /** The image itself, a URL. Without one, a soft stand-in is drawn. */
  imageSrc?: string;
  /** The kind, in the small head: "Text", "Link", "Text, as code". */
  label: string;
  /** The whole content. An image has none. */
  text?: string;
  /** Where, when and how big. */
  facts: ClipboardFact[];
  /** A pin chip at the end of the head. */
  pinned?: boolean;
  /** The Copied chip at the end of the head. */
  copied?: boolean;
  /** The crossed-cloud line under the facts. */
  waiting?: boolean;
  /** One quiet line of words under the facts, such as "Ctrl O opens it in the browser.". */
  note?: string;
  /** Where the note sits: under the facts, or (copied HTML) under the content. */
  noteFirst?: boolean;
  /** For a hidden item: its words are shown. Lasts while the item is open. */
  shown?: boolean;
  onShownChange?: (shown: boolean) => void;
  className?: string;
};

/**
 * The pane beside the list in the launcher: the whole content of the
 * highlighted item and where it came from.
 */
export function ClipboardPreview({
  entryId,
  kind,
  imageSrc,
  label,
  text,
  facts,
  pinned,
  copied,
  waiting,
  note,
  noteFirst,
  shown,
  onShownChange,
  className,
}: ClipboardPreviewProps) {
  const noteLine = note ? (
    <span className="type-caption tracking-[0]! text-text-2 normal-case">
      {note}
    </span>
  ) : null;
  return (
    <div
      className={cx(
        "flex min-h-[0] min-w-[0] flex-col gap-3 p-4 in-[.compact]:p-3",
        className,
      )}
    >
      <div className="flex min-h-6 items-center gap-2">
        <span className="type-caption min-w-[0] flex-1 tracking-[.04em]! text-text-2 uppercase">
          {label}
        </span>
        {pinned ? (
          <Chip kind="accent">
            <span className="flex">
              <PushPin
                weight="regular"
                aria-hidden="true"
                className="size-3!"
              />
            </span>
            Pinned
          </Chip>
        ) : null}
        {copied ? <CopiedChip /> : null}
      </div>
      <Content
        kind={kind}
        text={text}
        imageSrc={imageSrc}
        entryId={entryId}
        shown={shown}
        onShownChange={onShownChange}
      />
      {noteFirst ? noteLine : null}
      <dl className="m-[0] grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 type-label">
        {facts.map((fact) => (
          <Fragment key={fact.term}>
            <dt className="text-text-2">{fact.term}</dt>
            <dd className="m-[0] text-text [overflow-wrap:anywhere]">
              {fact.detail}
            </dd>
          </Fragment>
        ))}
      </dl>
      {noteFirst ? null : noteLine}
      {waiting ? <WaitingMark className="type-label text-text-2" /> : null}
    </div>
  );
}

export type ClipboardPreviewEmptyProps = {
  /** The sentence for a clipboard with nothing in it. */
  children: ReactNode;
  className?: string;
};

/** The pane when nothing was copied yet: one sentence in the middle. */
export function ClipboardPreviewEmpty({
  children,
  className,
}: ClipboardPreviewEmptyProps) {
  return (
    <div
      className={cx(
        "flex min-h-[0] flex-1 items-center justify-center p-4 text-center in-[.compact]:p-3",
        className,
      )}
    >
      <EmptyLine className="max-w-[32ch] p-[0]!">{children}</EmptyLine>
    </div>
  );
}

const actionButton =
  "h-auto! min-h-control-lg! justify-start! px-3! py-2! text-left leading-[1.25] whitespace-normal!";

export type ClipboardSheetProps = {
  /** The clipboard entry's id. A hidden entry opens masked each time this changes. */
  entryId: string;
  kind: ClipboardKind;
  /** The image itself, a URL. Without one, a soft stand-in is drawn. */
  imageSrc?: string;
  /** The kind, as the sheet's title: "Link", "Text", "Hidden text". */
  label: string;
  /** Where it was copied, under the title. */
  device: string;
  /** When it was copied, under the title. */
  when: string;
  /** The whole content. An image has none. */
  text?: string;
  /** The one line of facts under the content: "Text · 41 characters". */
  facts: string;
  /** A pinned item: Pin reads Unpin. */
  pinned?: boolean;
  /** Home cannot be reached: Send to a device is dimmed. A hidden item is always dimmed: it stays on its computer. */
  sendDisabled?: boolean;
  /** The field has a copy button at its end. */
  copyable?: boolean;
  /** For a hidden item: its words are shown. Lasts while the item is open. */
  shown?: boolean;
  onShownChange?: (shown: boolean) => void;
  onCopy?: () => void;
  onOpen?: () => void;
  onSave?: () => void;
  onTogglePin?: () => void;
  onSend?: () => void;
  onDelete?: () => void;
  className?: string;
};

/**
 * What a clipboard item puts inside the core sheet: the kind and where and
 * when under it, the content, one line of facts and the six actions as
 * larger buttons in two columns. The sheet's frame is the sheet's own.
 */
export function ClipboardSheet({
  entryId,
  kind,
  imageSrc,
  label,
  device,
  when,
  text,
  facts,
  pinned,
  sendDisabled,
  copyable,
  shown,
  onShownChange,
  onCopy,
  onOpen,
  onSave,
  onTogglePin,
  onSend,
  onDelete,
  className,
}: ClipboardSheetProps) {
  const HeadIcon = kind === "image" ? ImageIcon : kindIcons[kind];
  return (
    <div className={cx("flex min-w-[0] flex-col gap-3", className)}>
      {/* Room is kept at the end for the sheet's close button. */}
      <div className="flex min-w-[0] items-center gap-2 pr-[calc(var(--control-h-sm)+var(--s-2))]">
        <span className="flex flex-none text-text-2">
          <Icon icon={HeadIcon} />
        </span>
        <span className="flex min-w-[0] flex-col">
          <span className="type-body-strong">{label}</span>
          <span className="type-label overflow-hidden text-ellipsis whitespace-nowrap text-text-2">
            Copied on {device} · {when}
          </span>
        </span>
      </div>
      <Content
        kind={kind}
        text={text}
        imageSrc={imageSrc}
        entryId={entryId}
        sheet
        copyable={copyable}
        shown={shown}
        onShownChange={onShownChange}
      />
      <div className="type-label text-text-2">{facts}</div>
      <div className="grid grid-cols-2 gap-2">
        <Button
          kind="primary"
          icon={<Copy />}
          className={actionButton}
          onClick={onCopy}
        >
          Copy
        </Button>
        <Button
          icon={<ArrowSquareOut />}
          className={actionButton}
          onClick={onOpen}
        >
          Open
        </Button>
        <Button icon={<FloppyDisk />} className={actionButton} onClick={onSave}>
          Save to a file
        </Button>
        <Button
          icon={<PushPin />}
          className={actionButton}
          onClick={onTogglePin}
        >
          {pinned ? "Unpin" : "Pin"}
        </Button>
        <Button
          icon={<ArrowUp />}
          disabled={sendDisabled || kind === "hidden"}
          className={actionButton}
          onClick={onSend}
        >
          Send to a device
        </Button>
        <Button
          kind="danger"
          icon={<Trash />}
          className={actionButton}
          onClick={onDelete}
        >
          Delete
        </Button>
      </div>
    </div>
  );
}
