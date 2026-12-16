import { useLayoutEffect, useRef, useState } from "react";
import { Button } from "../../../core/button/Button";
import { cx } from "../../../core/shared/hooks";

/** One value of the call: the argument's readable name and its plain text. */
export type ApprovalValueRow = { label: string; value: string };

export type ApprovalViewProps = {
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
 * tool's description as the heading, one row per value with its name as a
 * small label above it, the tool's technical name, then Approve and Deny.
 * Every value has the same weight; a long one is cut after four lines with
 * "Show more". Design A, "Label and value rows" (decision 1644).
 */
export function ApprovalView({
  description,
  rows,
  toolName,
  onApprove,
  onDeny,
  className,
}: ApprovalViewProps) {
  return (
    <div className={cx("flex flex-col gap-3", className)}>
      <h2 className="type-heading m-0 text-text">{description}</h2>
      {rows.length > 0 ? (
        <dl className="m-0 rounded-md border border-line border-solid bg-control">
          {rows.map((row, index) => (
            <div
              // The rows of one call never change order, and two may share a label.
              key={index}
              className={cx(
                "flex flex-col gap-1 p-3",
                index > 0 && "border-line border-t border-solid",
              )}
            >
              <dt className="type-caption text-text-2 uppercase tracking-[0.04em]!">
                {row.label}
              </dt>
              <ApprovalValue value={row.value} />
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

/** A value, cut after four lines with "Show more" when it is longer. */
function ApprovalValue({ value }: { value: string }) {
  const text = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  // Measured again for a new value, and when it closes.
  useLayoutEffect(() => {
    const element = text.current;
    if (!element || open) return;
    setCut(element.scrollHeight > element.clientHeight + 1);
  }, [value, open]);
  return (
    <dd className="m-0 flex flex-col items-start gap-1">
      <span
        ref={text}
        className={cx(
          "type-body whitespace-pre-wrap text-text [overflow-wrap:anywhere]",
          !open && "line-clamp-4",
        )}
      >
        {value}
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
