import { Sparkle } from "@heem/assets/icons";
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
  className?: string;
};

/**
 * What an approval shows for a tool without a read-back of its own: the
 * assistant that asks, the tool's description as the heading, one row per
 * value with its name as a small label above it, the tool's technical name,
 * then Approve and Deny. Every value has the same weight; a long one is cut
 * after four lines with "Show more". Design A, "Label and value rows".
 *
 * Two calls that differ never look the same: a placeholder word is muted and
 * slanted, an invisible or direction-changing character shows as its code,
 * and each value keeps its own direction.
 */
export function ApprovalView({
  assistantName,
  description,
  rows,
  toolName,
  onApprove,
  onDeny,
  className,
}: ApprovalViewProps) {
  return (
    <div className={cx("flex flex-col gap-3", className)}>
      <div className="flex flex-col gap-1">
        <div className="type-body-strong flex items-center gap-2 text-text [&>svg]:size-icon-sm!">
          <Sparkle aria-hidden />
          <span>{assistantName} asks</span>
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
                <bdi>
                  <VisibleText text={row.label} inName />
                </bdi>
              </dt>
              <ApprovalValues values={row.values} />
            </div>
          ))}
        </dl>
      ) : null}
      {/* The caption's font shorthand would set the family back: the marks win. */}
      <span className="type-caption font-code! font-semibold! text-text-2">
        {toolName}
      </span>
      <div className="grid grid-cols-2 gap-2">
        <Button kind="primary" block onClick={onApprove}>
          Approve
        </Button>
        <Button block onClick={onDeny}>
          Deny
        </Button>
      </div>
    </div>
  );
}

/** The values of a row, one per line, cut after four lines with "Show more". */
function ApprovalValues({ values }: { values: readonly ApprovalValue[] }) {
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
              <bdi>
                <VisibleText text={value.value_text} />
              </bdi>
            )}
          </Fragment>
        ))}
      </span>
      {cut || open ? (
        <button
          type="button"
          className="type-label cursor-pointer border-0 bg-transparent p-0 font-semibold text-accent"
          onClick={() => setOpen(!open)}
        >
          {open ? "Show less" : "Show more"}
        </button>
      ) : null}
    </dd>
  );
}

/**
 * Text with every invisible or direction-changing character shown as a small
 * mark with its code, "U+200B". The same characters as the server's
 * `is_hidden_character`. A value keeps its line breaks; a name does not.
 */
function VisibleText({
  text,
  inName = false,
}: {
  text: string;
  inName?: boolean;
}) {
  const parts: (string | number)[] = [];
  let plain = "";
  for (const character of text) {
    const code = character.codePointAt(0) ?? 0;
    if (isHiddenCharacter(code, inName)) {
      if (plain) parts.push(plain);
      plain = "";
      parts.push(code);
    } else {
      plain += character;
    }
  }
  if (plain) parts.push(plain);
  return (
    <>
      {parts.map((part, index) =>
        typeof part === "string" ? (
          part
        ) : (
          <span
            // The parts of one text never change order.
            key={index}
            data-hidden-character
            className="type-caption mx-[1px] inline-block rounded-sm border border-line border-solid px-1 align-middle font-code! text-text-2 not-italic"
          >
            {`U+${part.toString(16).toUpperCase().padStart(4, "0")}`}
          </span>
        ),
      )}
    </>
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
