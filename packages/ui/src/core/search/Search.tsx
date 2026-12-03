import { MagnifyingGlass, X } from "@heem/assets/icons";
import { motion } from "motion/react";
import {
  Children,
  type ChangeEvent,
  type InputHTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { useMotionTokens } from "../../motion";
import { Button } from "../button/Button";
import { cx, useControlled, useIsReducedMotion } from "../shared/hooks";
import { splitMatches } from "./search";

export type SearchProps = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "value" | "defaultValue" | "onChange" | "type" | "size"
> & {
  /** The large line at the top of the launcher: no border, no label. */
  launcher?: boolean;
  value?: string;
  defaultValue?: string;
  onChange?: (event: ChangeEvent<HTMLInputElement>) => void;
  /** Called when the Clear button, or Escape, empties the field. */
  onClear?: () => void;
  /** Goes on the outer element. */
  className?: string;
};

const input =
  "min-w-[0] flex-1 appearance-none bg-transparent text-ellipsis outline-none placeholder:text-text-3 " +
  "[&::-webkit-search-cancel-button]:hidden [&::-webkit-search-decoration]:hidden";

/**
 * Two forms. The regular one is a text field with a magnifying glass and a
 * Clear button once something is typed. With `launcher` it is the large line
 * of the launcher window: put it in thick glass, and the results under it.
 */
export function Search({
  launcher,
  value,
  defaultValue,
  onChange,
  onClear,
  disabled,
  placeholder,
  className,
  "aria-label": ariaLabel,
  ...rest
}: SearchProps) {
  const field = useRef<HTMLInputElement>(null);
  const [current, setCurrent] = useControlled(value, defaultValue ?? "");
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  // The typed words slide out before the field is emptied.
  const [leaving, setLeaving] = useState(false);
  const leaveTimer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(leaveTimer.current), []);

  // A controlled field is emptied by its owner, in `onClear`.
  const empty = () => {
    setLeaving(false);
    setCurrent("");
    onClear?.();
  };
  const clear = () => {
    field.current?.focus();
    if (reduced) return empty();
    setLeaving(true);
    window.clearTimeout(leaveTimer.current);
    leaveTimer.current = window.setTimeout(empty, t.fast * 1000);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    rest.onKeyDown?.(event);
    if (event.key === "Escape" && current !== "" && !event.defaultPrevented) {
      event.preventDefault();
      event.stopPropagation();
      clear();
    }
  };

  const text = (
    <input
      {...rest}
      ref={field}
      type="search"
      enterKeyHint="search"
      value={current}
      disabled={disabled}
      placeholder={placeholder}
      aria-label={ariaLabel ?? placeholder}
      onKeyDown={onKeyDown}
      onChange={(event) => {
        setCurrent(event.target.value);
        onChange?.(event);
      }}
      className={cx(
        input,
        "[transition:opacity_var(--t-fast)_var(--ease),translate_var(--t-fast)_var(--ease)]",
        leaving &&
          "translate-x-2 opacity-0 motion-reduce:translate-x-[0px] in-[.reduced-motion]:translate-x-[0px]",
      )}
    />
  );

  if (launcher) {
    return (
      <div
        className={cx(
          "flex h-[calc(var(--control-h-lg)+var(--s-1))] items-center gap-3 px-5",
          "type-heading text-text caret-accent [font-weight:500]!",
          disabled && "pointer-events-none text-text-3",
          className,
        )}
      >
        <span className="flex shrink-0 text-text-2 [&>svg]:size-icon!">
          <MagnifyingGlass />
        </span>
        {text}
      </div>
    );
  }

  const hasText = current !== "" && !leaving;
  return (
    <div
      className={cx(
        "flex h-control w-full min-w-[0] items-center gap-2 rounded-md border border-solid border-line bg-control px-3",
        "type-body text-text caret-accent hover:bg-control-hover",
        "outline-solid outline-transparent outline-focus outline-offset-focus focus-within:outline-accent",
        "transition-colors duration-fast ease-standard",
        disabled && "pointer-events-none text-text-3 hover:bg-control",
        className,
      )}
    >
      <span
        className={cx(
          "flex shrink-0 [&>svg]:size-icon-sm!",
          disabled ? "text-text-3" : "text-text-2",
        )}
      >
        <MagnifyingGlass />
      </span>
      {text}
      {/* Always there, so the field does not change: it fades and scales in. */}
      <span
        aria-hidden={!hasText}
        className={cx(
          "-mr-1 flex shrink-0 [transition:scale_var(--t-fast)_var(--spring),opacity_var(--t-fast)_var(--ease)]",
          hasText
            ? "scale-100 opacity-100"
            : "pointer-events-none scale-80 opacity-0 motion-reduce:scale-100 in-[.reduced-motion]:scale-100",
        )}
      >
        <Button
          kind="quiet"
          size="small"
          iconOnly
          aria-label="Clear"
          icon={<X />}
          tabIndex={hasText && !disabled ? 0 : -1}
          disabled={disabled}
          onClick={clear}
        />
      </span>
    </div>
  );
}

/** The part of a result's text that matched, in the soft ground of the accent. */
export function Highlight({ text, query }: { text: string; query: string }) {
  return (
    <>
      {splitMatches(text, query).map((part, index) =>
        part.matched ? (
          <mark
            // The parts of one text have no other name than their place.
            key={index}
            className="rounded-xs bg-accent-soft px-[1px] text-text"
          >
            {part.text}
          </mark>
        ) : (
          part.text
        ),
      )}
    </>
  );
}

/**
 * The results under the launcher line, set apart by a divider. The lines
 * arrive one after another.
 */
export function SearchResults({
  className,
  children,
}: {
  className?: string;
  children?: ReactNode;
}) {
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  return (
    <div
      className={cx(
        "flex flex-col gap-[10px] border-t border-solid border-line px-5 py-3",
        className,
      )}
    >
      {Children.map(children, (child, place) => (
        <motion.div
          initial={{ opacity: 0, y: reduced ? 0 : 8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{
            duration: t.base,
            ease: t.ease,
            delay: t.fast * place,
          }}
        >
          {child}
        </motion.div>
      ))}
    </div>
  );
}
