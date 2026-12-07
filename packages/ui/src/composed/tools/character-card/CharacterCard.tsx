import { House, UserCircle } from "@heem/assets/icons";
import type { ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Chip } from "../../../core/chip/Chip";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";

/** Whose assistant it is: the whole household's, or one person's. */
export type CharacterRole = "household" | "personal";

/**
 * How the card lies. `beside`: a column of its own beside the settings.
 * `across`: a narrow page, the figure at the start and the words beside it.
 * `in-sheet`: the opened form inside a sheet, which is the glass.
 */
export type CharacterCardForm = "beside" | "across" | "in-sheet";

export type CharacterCardProps = {
  /**
   * The assistant's whole figure, drawn by the figure view. It is given its
   * size as the CSS variable `--size` (96, compact 72; 40 across).
   */
  figure: ReactNode;
  name: string;
  /** The words that wake it, without the "Say": `Hey Juno`. */
  wakePhrase: string;
  kind: CharacterRole;
  /** The device it talks on now: the line "Talking now on ..." shows. Left out, the card is idle. */
  talkingOn?: string;
  form?: CharacterCardForm;
  /** Keeps the card in view, 16 from the top, while the settings scroll. */
  sticky?: boolean;
  /** Where glass cannot be blurred. */
  fallback?: "no-blur" | "solid";
  className?: string;
};

const roles: Record<CharacterRole, { icon: ReactNode; label: string }> = {
  household: { icon: <House />, label: "Household assistant" },
  personal: { icon: <UserCircle />, label: "Personal assistant" },
};

const nameClamp =
  "m-[0] max-w-full overflow-hidden [overflow-wrap:anywhere] text-text [-webkit-box-orient:vertical] [-webkit-line-clamp:2] [display:-webkit-box]";

/**
 * A glass card with the assistant's whole figure, its name, the phrase that
 * wakes it and a chip for its role. While the assistant talks somewhere it
 * adds one line with a green dot. Not pressable. The figure is a slot.
 */
export function CharacterCard({
  figure,
  name,
  wakePhrase,
  kind,
  talkingOn,
  form = "beside",
  sticky,
  fallback,
  className,
}: CharacterCardProps) {
  const across = form === "across";
  const inSheet = form === "in-sheet";
  const { icon, label } = roles[kind];

  const figureBox = (
    <span
      className={cx(
        "flex flex-none",
        across
          ? "[--size:40px]"
          : "mb-2 [--size:96px] [.compact_&]:[--size:72px]",
      )}
    >
      {figure}
    </span>
  );
  const roleChip = (
    <Chip className="mt-1">
      {icon}
      {label}
    </Chip>
  );
  const state = talkingOn ? (
    <div className="type-label mt-1 flex max-w-full items-center gap-2 text-text-2">
      <Dot kind="success" />
      <span>Talking now on {talkingOn}</span>
    </div>
  ) : null;

  const layout = across
    ? "w-full flex-row gap-4 p-4 text-left"
    : cx(
        "w-[280px] flex-col items-center gap-2 text-center",
        "pt-6 pr-4 pb-4 pl-4",
        "[.compact_&]:w-[248px] [.compact_&]:pt-4 [.compact_&]:pr-3 [.compact_&]:pb-3 [.compact_&]:pl-3",
      );
  const classes = cx(
    "box-border flex min-w-[0] flex-none",
    inSheet ? "w-full flex-col items-center gap-2 pt-4 text-center" : layout,
    sticky && "sticky top-4 self-start",
    className,
  );

  const body = across ? (
    <>
      {figureBox}
      <div className="flex min-w-[0] flex-1 flex-col items-start gap-1">
        <h3 className={cx(nameClamp, "type-heading")}>{name}</h3>
        <p className="type-label m-[0] max-w-full text-text-2 [overflow-wrap:anywhere]">
          Say “{wakePhrase}”
        </p>
        {roleChip}
        {state}
      </div>
    </>
  ) : (
    <>
      {figureBox}
      <h3 className={cx(nameClamp, "type-title [.compact_&]:type-heading")}>
        {name}
      </h3>
      <p className="type-label m-[0] max-w-full text-text-2 [overflow-wrap:anywhere]">
        Say “{wakePhrase}”
      </p>
      {roleChip}
      {state}
    </>
  );

  if (inSheet) return <div className={classes}>{body}</div>;
  return (
    <Glass fallback={fallback} className={classes}>
      {body}
    </Glass>
  );
}

/**
 * Several cards side by side, as many as fit, wrapping below that. They are
 * the same size, so the figures stand on one line.
 */
export function CharacterCardRow({
  className,
  children,
}: {
  className?: string;
  children: ReactNode;
}) {
  return (
    <div
      className={cx(
        "flex w-full flex-wrap items-stretch gap-3",
        "[&>*]:min-w-[160px] [&>*]:flex-[1_1_0] [&>*]:w-auto!",
        className,
      )}
    >
      {children}
    </div>
  );
}
