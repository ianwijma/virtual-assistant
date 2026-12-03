import {
  type HTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  useRef,
} from "react";
import {
  cx,
  useChosenBox,
  useControlled,
  useIsReducedMotion,
} from "../shared/hooks";
import { nextEnabledIndex } from "./segmented";

export type SegmentOption = {
  value: string;
  /** The word. Leave it out for an icon alone, and give a `title`. */
  label?: ReactNode;
  icon?: ReactNode;
  /** The tooltip, and the name for a screen reader when there is no word. */
  title?: string;
  disabled?: boolean;
};

export type SegmentedProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "onChange" | "defaultValue"
> & {
  options: SegmentOption[];
  value?: string;
  defaultValue?: string;
  onValueChange?: (value: string) => void;
  /** As wide as its place, the parts sharing the width equally. */
  block?: boolean;
  /** The whole group is quiet. */
  disabled?: boolean;
};

const group =
  "relative gap-[2px] rounded-sm border border-solid border-line bg-control p-[3px] min-w-[0] " +
  "[--seg-r:calc(var(--r-sm)-3px)]";

const segment =
  "relative z-[1] flex cursor-pointer select-none items-center justify-center gap-2 whitespace-nowrap " +
  "h-[calc(var(--control-h)-8px)] rounded-[var(--seg-r)] border-0 type-label " +
  "[transition:background-color_var(--t-fast)_var(--ease),color_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring)] " +
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent " +
  "active:scale-[.97] motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1]";

function ground(
  chosen: boolean,
  off: boolean,
  groupOff: boolean,
  thumb: boolean,
) {
  if (off) {
    if (!chosen) return "pointer-events-none bg-transparent text-text-3";
    return cx(
      "pointer-events-none bg-control",
      groupOff ? "text-text-2" : "text-text-3",
    );
  }
  if (chosen) {
    return cx(
      "text-text",
      thumb ? "bg-transparent" : "bg-glass-solid shadow-control",
    );
  }
  return "bg-transparent text-text-2 hover:bg-control-hover hover:text-text active:bg-control-hover active:text-text";
}

/** Chooses one of two to four short options, all in sight. One is always chosen. */
export function Segmented({
  options,
  value,
  defaultValue,
  onValueChange,
  block,
  disabled = false,
  className,
  onKeyDown,
  ...rest
}: SegmentedProps) {
  const [chosen, choose] = useControlled<string | undefined>(
    value,
    defaultValue,
    onValueChange as ((next: string | undefined) => void) | undefined,
  );
  const reduced = useIsReducedMotion();
  const root = useRef<HTMLDivElement>(null);
  const box = useChosenBox(root, '[aria-checked="true"]', chosen);
  const offs = options.map((option) => disabled || !!option.disabled);
  const chosenIndex = options.findIndex((option) => option.value === chosen);
  // One thumb slides from segment to segment. It is left out when the
  // chosen segment is disabled, and with reduced motion.
  const thumb = !reduced && box !== null && !offs[chosenIndex];
  // Only one segment is a tab stop: the chosen one, or the first enabled.
  const stop =
    chosenIndex >= 0 && !offs[chosenIndex] ? chosenIndex : offs.indexOf(false);

  function move(event: KeyboardEvent<HTMLDivElement>) {
    onKeyDown?.(event);
    if (event.defaultPrevented) return;
    const step =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? 1
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? -1
          : 0;
    if (step === 0) return;
    event.preventDefault();
    const from = chosenIndex >= 0 ? chosenIndex : stop;
    const to = nextEnabledIndex(offs, from, step);
    const next = options[to];
    if (!next) return;
    choose(next.value);
    root.current?.querySelectorAll<HTMLElement>('[role="radio"]')[to]?.focus();
  }

  return (
    <div
      ref={root}
      role="radiogroup"
      aria-disabled={disabled || undefined}
      onKeyDown={move}
      className={cx(
        group,
        block ? "flex w-full" : "inline-flex",
        disabled && "pointer-events-none",
        className,
      )}
      {...rest}
    >
      {thumb && box ? (
        <span
          aria-hidden
          className="pointer-events-none absolute top-[3px] bottom-[3px] left-[0] z-0 rounded-[var(--seg-r)] bg-glass-solid shadow-control [transition:transform_var(--t-base)_var(--spring),width_var(--t-base)_var(--spring)]"
          style={{ width: box.width, transform: `translateX(${box.x}px)` }}
        />
      ) : null}
      {options.map((option, index) => {
        const isChosen = index === chosenIndex;
        const alone = option.label === undefined;
        return (
          // biome-ignore lint/a11y/useSemanticElements: a button that is one choice of a radio group
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={isChosen}
            aria-label={alone ? option.title : undefined}
            title={option.title}
            disabled={offs[index]}
            tabIndex={index === stop ? 0 : -1}
            onClick={() => choose(option.value)}
            className={cx(
              segment,
              alone ? "px-4 [&>svg]:size-icon!" : "px-3 [&>svg]:size-icon-sm!",
              block ? "flex-1" : "flex-none",
              ground(isChosen, !!offs[index], disabled, thumb),
            )}
          >
            {option.icon}
            {alone ? null : option.label}
          </button>
        );
      })}
    </div>
  );
}
