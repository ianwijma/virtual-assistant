import { Sparkle, Warning } from "@heem/assets/icons";
import { Fragment, useLayoutEffect, useRef, useState } from "react";
import { Button } from "../../../core/button/Button";
import { cx } from "../../../core/shared/hooks";

/**
 * One value of a row: the call's own text, or a placeholder word for a value
 * without text ("Empty", "Not given", "Yes"), drawn unlike a text value.
 */
export type ApprovalValue = {
  value_kind: "text" | "placeholder";
  value_text: string;
};

/** One row of the call: the argument's name and its values. */
export type ApprovalValueRow = {
  label: string;
  /** The exact name, shown as written: two names would read the same. */
  label_is_exact_name: boolean;
  values: readonly ApprovalValue[];
};

export type ApprovalViewProps = {
  /** The assistant that asks: the head line "Juno asks". */
  assistantName: string;
  /** What the tool does: the heading. */
  description: string;
  /** One row per value, in the order the server gives them. */
  rows: readonly ApprovalValueRow[];
  /** The tool's technical name, small under the rows. */
  toolName: string;
  onApprove?: () => void;
  onDeny?: () => void;
  /** The answer that may have arrived: only that one can be given again. */
  sent?: ApprovalAnswer;
  /** It is on its way: the buttons take no press. */
  waiting?: boolean;
  /** One line under the buttons, such as why nothing was sent. */
  note?: string;
  /** What came of it, in place of the buttons. */
  outcome?: string;
  className?: string;
};

export type ApprovalAnswer = "approve" | "refuse";

/**
 * Approve and Deny, side by side. A button that waits keeps the keyboard focus,
 * so neither is ever disabled.
 */
export function ApprovalButtons({
  onApprove,
  onDeny,
  sent,
  waiting,
  note,
}: Pick<
  ApprovalViewProps,
  "onApprove" | "onDeny" | "sent" | "waiting" | "note"
>) {
  const button = (
    answer: ApprovalAnswer,
    word: string,
    onPress: (() => void) | undefined,
  ) => {
    const other = sent !== undefined && sent !== answer;
    // Once nothing is on its way, only the sent answer is offered.
    if (other && !waiting) return null;
    return (
      <Button
        key={answer}
        kind={answer === "approve" ? "primary" : undefined}
        block
        waiting={waiting && !other}
        aria-disabled={waiting || undefined}
        className={other ? "opacity-50" : undefined}
        onClick={waiting ? undefined : onPress}
      >
        {sent === answer && !waiting ? `${word} again` : word}
      </Button>
    );
  };
  return (
    <div className="flex flex-col gap-2">
      <div className="grid auto-cols-fr grid-flow-col gap-2">
        {button("approve", "Approve", onApprove)}
        {button("refuse", "Deny", onDeny)}
      </div>
      {note ? (
        <p role="status" className="type-label m-0 text-text-2">
          {note}
        </p>
      ) : null}
    </div>
  );
}

/**
 * What an approval shows for a tool without a read-back of its own: the
 * assistant that asks, the tool's description as the heading, one row per
 * value with its name as a small label above it, the tool's technical name,
 * then Approve and Deny. Every value has the same weight; a long one is cut
 * after four lines with "Show more". Design A, "Label and value rows".
 *
 * Two calls that differ never look the same: a placeholder word is muted and
 * slanted, a text with invisible or direction-changing characters is shown
 * without them and gets the line "This text holds hidden characters." under
 * its value, and each value keeps its own direction.
 */
export function ApprovalView({
  assistantName,
  description,
  rows,
  toolName,
  onApprove,
  onDeny,
  sent,
  waiting,
  note,
  outcome,
  className,
}: ApprovalViewProps) {
  return (
    <div className={cx("flex flex-col gap-3", className)}>
      <div className="flex flex-col gap-1">
        <div className="type-body-strong flex items-center gap-2 text-text [&>svg]:size-icon-sm!">
          <Sparkle aria-hidden />
          <span>{assistantName.trim() || "The assistant"} asks</span>
        </div>
        <h2 className="type-heading m-0 text-text">{description}</h2>
      </div>
      {rows.length > 0 ? (
        <dl className="m-0 rounded-md border border-line border-solid bg-control">
          {rows.map((row, index) => (
            <div
              // The rows of one call never change order.
              key={index}
              className={cx(
                "flex flex-col gap-1 p-3",
                index > 0 && "border-line border-t border-solid",
              )}
            >
              <dt
                className={cx(
                  "type-caption text-text-2",
                  row.label_is_exact_name
                    ? "font-code! font-semibold!"
                    : "uppercase tracking-[0.04em]!",
                )}
              >
                <bdi>{shownText(row.label, true)}</bdi>
              </dt>
              <ApprovalValues
                values={row.values}
                holdsHidden={rowHoldsHiddenCharacters(row)}
              />
            </div>
          ))}
        </dl>
      ) : null}
      {/* The caption's font shorthand would set the family back: the marks win. */}
      <span className="type-caption font-code! font-semibold! text-text-2">
        {toolName}
      </span>
      {outcome === undefined ? (
        <ApprovalButtons
          onApprove={onApprove}
          onDeny={onDeny}
          sent={sent}
          waiting={waiting}
          note={note}
        />
      ) : (
        <p role="status" className="type-body-strong m-0 text-text-2">
          {outcome}
        </p>
      )}
    </div>
  );
}

/**
 * The values of a row, one per line, cut after four lines with "Show more",
 * and the warning line when the row holds hidden characters.
 */
function ApprovalValues({
  values,
  holdsHidden,
}: {
  values: readonly ApprovalValue[];
  holdsHidden: boolean;
}) {
  const text = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  // Measured again for new values, and when it closes.
  useLayoutEffect(() => {
    const element = text.current;
    if (!element || open) return;
    setCut(element.scrollHeight > element.clientHeight + 1);
  }, [values, open]);
  return (
    <dd className="m-0 flex flex-col items-start gap-1">
      <span
        ref={text}
        className={cx(
          "type-body whitespace-pre-wrap text-text [overflow-wrap:anywhere]",
          !open && "line-clamp-4",
        )}
      >
        {values.map((value, index) => (
          <Fragment
            // The values of one row never change order.
            key={index}
          >
            {index > 0 ? "\n" : null}
            {value.value_kind === "placeholder" ? (
              <span data-placeholder className="text-text-2 italic">
                {value.value_text}
              </span>
            ) : (
              <bdi>{shownText(value.value_text, false)}</bdi>
            )}
          </Fragment>
        ))}
      </span>
      {cut || open ? (
        <button
          type="button"
          className="type-label cursor-pointer border-0 bg-transparent p-0 font-semibold text-accent-text"
          onClick={() => setOpen(!open)}
        >
          {open ? "Show less" : "Show more"}
        </button>
      ) : null}
      {holdsHidden ? (
        <p
          data-hidden-characters
          className="m-0 flex items-start gap-2 type-label text-text [font-weight:600]!"
        >
          <Warning
            aria-hidden
            className="mt-[1px] size-icon-sm flex-none text-warning"
          />
          <span>This text holds hidden characters.</span>
        </p>
      ) : null}
    </dd>
  );
}

/**
 * Whether the row's name or one of its text values holds hidden characters.
 * An exact name shows its hidden characters written out, as `\u{200B}`.
 */
function rowHoldsHiddenCharacters(row: ApprovalValueRow): boolean {
  return (
    shownText(row.label, true) !== row.label ||
    (row.label_is_exact_name && row.label.includes("\\u{")) ||
    row.values.some(
      (value) =>
        value.value_kind === "text" &&
        shownText(value.value_text, false) !== value.value_text,
    )
  );
}

/**
 * The text without its invisible or direction-changing characters: the same
 * characters as the server's `is_hidden_character`. An ordinary joiner stays,
 * between two emoji or two letters of a script that needs it. A value keeps
 * its line breaks; a name does not.
 */
function shownText(text: string, inName: boolean): string {
  const codes = Array.from(text, (character) => character.codePointAt(0) ?? 0);
  return codes
    .filter(
      (code, index) =>
        !isHiddenCharacter(code, inName) || isOrdinaryJoiner(codes, index),
    )
    .map((code) => String.fromCodePoint(code))
    .join("");
}

/** Arabic, Persian, Syriac and the Indic scripts, as the server's list. */
const JOINING_SCRIPT_RANGES: readonly (readonly [number, number])[] = [
  [0x0600, 0x074f],
  [0x0750, 0x077f],
  [0x08a0, 0x08ff],
  [0xfb50, 0xfdff],
  [0xfe70, 0xfefc],
  [0x0900, 0x0dff],
];

/** Emoji, their symbols, skin tones and the emoji presentation selector. */
const EMOJI_RANGES: readonly (readonly [number, number])[] = [
  [0x2600, 0x27bf],
  [0xfe0f, 0xfe0f],
  [0x1f000, 0x1faff],
];

/** The viramas of the Indic scripts, Devanagari to Sinhala. */
const VIRAMAS = new Set([
  0x094d, 0x09cd, 0x0a4d, 0x0acd, 0x0b4d, 0x0bcd, 0x0c4d, 0x0ccd, 0x0d4d,
  0x0dca,
]);

const inRanges = (
  code: number,
  ranges: readonly (readonly [number, number])[],
) => ranges.some(([first, last]) => code >= first && code <= last);

/** A letter, vowel sign or virama of a joining script; not a digit. */
function isJoiningLetter(code: number): boolean {
  return (
    inRanges(code, JOINING_SCRIPT_RANGES) &&
    (/\p{Alphabetic}/u.test(String.fromCodePoint(code)) || VIRAMAS.has(code))
  );
}

/** A part of an emoji; not a digit, such as a circled one. */
function isEmojiPart(code: number): boolean {
  return (
    inRanges(code, EMOJI_RANGES) && !/\p{N}/u.test(String.fromCodePoint(code))
  );
}

/**
 * A joiner or non-joiner between two letters of a joining script, or two
 * parts of an emoji, as the server's `is_ordinary_joiner`. Next to anything
 * else it is hidden: one warning too many beats one too few.
 */
function isOrdinaryJoiner(codes: readonly number[], index: number): boolean {
  const before = codes[index - 1];
  const after = codes[index + 1];
  if (codes[index] !== 0x200c && codes[index] !== 0x200d) return false;
  if (before === undefined || after === undefined) return false;
  return (
    (isJoiningLetter(before) && isJoiningLetter(after)) ||
    (isEmojiPart(before) && isEmojiPart(after))
  );
}

const HIDDEN_RANGES: readonly (readonly [number, number])[] = [
  [0x00ad, 0x00ad],
  [0x034f, 0x034f],
  [0x061c, 0x061c],
  [0x115f, 0x1160],
  [0x17b4, 0x17b5],
  [0x180b, 0x180f],
  [0x200b, 0x200f],
  [0x2028, 0x202e],
  [0x2060, 0x206f],
  [0x3164, 0x3164],
  [0xfeff, 0xfeff],
  [0xffa0, 0xffa0],
  [0xfff9, 0xfffb],
  [0xe0000, 0xe007f],
];

function isHiddenCharacter(code: number, inName: boolean): boolean {
  if (code === 0x0a) return inName;
  // Control characters, as Rust's char::is_control.
  if (code < 0x20 || (code >= 0x7f && code <= 0x9f)) return true;
  return HIDDEN_RANGES.some(([first, last]) => code >= first && code <= last);
}
