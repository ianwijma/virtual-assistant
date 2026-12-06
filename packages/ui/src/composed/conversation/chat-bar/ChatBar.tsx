import { ArrowUp, Microphone } from "@heem/assets/icons";
import {
  type HTMLAttributes,
  type KeyboardEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { RoundButton } from "../../../core/round-button/RoundButton";
import { cx, useControlled } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";

export type ChatBarProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children" | "onChange"
> & {
  value?: string;
  defaultValue?: string;
  /** The new value, for typing and for the empty field after a send. */
  onValueChange?: (value: string) => void;
  /** Called with the words when send or Enter is pressed. */
  onSend?: (text: string) => void;
  /** Shows the microphone at the start; it starts a call. */
  onCall?: () => void;
  /** Home cannot be reached: the field and send are off. */
  unreachable?: boolean;
  /** Inside a glass column: the control ground and a hairline, never glass on glass. */
  inColumn?: boolean;
  placeholder?: string;
  /** The words of the placeholder while home cannot be reached. */
  unreachablePlaceholder?: string;
};

/**
 * The glass pill at the foot of a chat: a message field and the one primary
 * button, send. The field grows with its words up to eight lines, the pill
 * grows upward, and its round ends become large round corners.
 */
export function ChatBar({
  value,
  defaultValue,
  onValueChange,
  onSend,
  onCall,
  unreachable,
  inColumn,
  placeholder = "Type to Juno…",
  unreachablePlaceholder = "Cannot reach home right now",
  className,
  ...rest
}: ChatBarProps) {
  const [current, setCurrent] = useControlled(
    value,
    defaultValue ?? "",
    onValueChange,
  );
  const area = useRef<HTMLTextAreaElement>(null);
  const [grown, setGrown] = useState(false);

  // More than one line: the corners are no longer a full round.
  useLayoutEffect(() => {
    const node = area.current;
    if (!node) return;
    const lineHeight = Number.parseFloat(getComputedStyle(node).lineHeight);
    const padding =
      Number.parseFloat(getComputedStyle(node).paddingTop) +
      Number.parseFloat(getComputedStyle(node).paddingBottom);
    setGrown(node.scrollHeight - padding > lineHeight * 1.5);
    // Also when the bar goes offline: the placeholder and the state change what fits.
  }, [current, unreachable]);

  // Without a handler nothing can be sent, so the words are kept.
  const ready = current.trim() !== "" && !unreachable && onSend !== undefined;
  const send = () => {
    if (!ready || !onSend) return;
    onSend(current);
    setCurrent("");
  };
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (
      event.key === "Enter" &&
      !event.shiftKey &&
      !event.nativeEvent.isComposing
    ) {
      event.preventDefault();
      send();
    }
  };

  const bar = cx(
    "flex w-full items-end gap-1 p-1",
    grown ? "rounded-xl!" : "rounded-full!",
    inColumn &&
      "border border-solid border-line bg-control shadow-none backdrop-filter-none",
    className,
  );
  const content = (
    <>
      {onCall ? (
        <RoundButton
          size="small"
          icon={<Microphone />}
          aria-label="Start a call"
          disabled={unreachable}
          onClick={onCall}
        />
      ) : null}
      <div
        className={cx(
          "flex min-w-[0] flex-1 items-end gap-2 border border-solid border-line type-body text-text caret-accent",
          "min-h-[var(--control-h)] pr-[calc((var(--control-h)-var(--control-h-sm))/2)] pl-4",
          "outline-solid outline-transparent outline-focus outline-offset-focus focus-within:outline-accent",
          "transition-colors duration-fast ease-standard",
          inColumn ? "bg-glass-solid" : "bg-control hover:bg-control-hover",
          grown ? "rounded-[calc(var(--r-xl)-var(--s-1))]" : "rounded-full",
          unreachable && "pointer-events-none text-text-3",
        )}
      >
        <textarea
          ref={area}
          rows={1}
          // Unreachable: the draft stays inside, the offline words show.
          value={unreachable ? "" : current}
          disabled={unreachable}
          placeholder={unreachable ? unreachablePlaceholder : placeholder}
          aria-label={unreachable ? unreachablePlaceholder : placeholder}
          enterKeyHint="send"
          onChange={(event) => setCurrent(event.target.value)}
          onKeyDown={onKeyDown}
          className={cx(
            "field-sizing-content min-w-[0] flex-1 resize-none overflow-y-auto bg-transparent outline-none [scrollbar-width:thin]",
            "max-h-[calc(8lh+var(--control-h)-1lh-2px)] py-[calc((var(--control-h)-1lh-2px)/2)] placeholder:text-text-3",
            "whitespace-pre-wrap [overflow-wrap:anywhere]",
          )}
        />
        <button
          type="button"
          aria-label="Send"
          disabled={!ready}
          onClick={send}
          className={cx(
            "mb-[calc((var(--control-h)-2px-var(--control-h-sm))/2)] grid size-control-sm shrink-0 cursor-pointer place-items-center rounded-full bg-accent text-on-accent",
            "[transition:background-color_var(--t-fast)_var(--ease),color_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring)] active:scale-[.94]",
            "motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1]",
            "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent",
            "hover:bg-[color-mix(in_srgb,var(--accent)_88%,var(--text))] active:bg-[color-mix(in_srgb,var(--accent)_78%,var(--text))]",
            "disabled:pointer-events-none disabled:bg-control-hover disabled:text-text-3",
            "[&>svg]:size-icon-sm!",
          )}
        >
          <ArrowUp />
        </button>
      </div>
    </>
  );

  // In a column the bar is a plain surface, so its controls take that ground.
  if (inColumn) {
    return (
      <div data-surface="" className={bar} {...rest}>
        {content}
      </div>
    );
  }
  return (
    <Glass className={bar} {...rest}>
      {content}
    </Glass>
  );
}
