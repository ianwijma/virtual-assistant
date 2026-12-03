import { CaretDown } from "@heem/assets/icons";
import { motion } from "motion/react";
import {
  type ButtonHTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { useMotionTokens } from "../../motion";
import { cx, useControlled, useIsReducedMotion } from "../shared/hooks";
import {
  type MenuCloseReason,
  MenuItem,
  type MenuOpening,
  MenuPopup,
} from "../menu/Menu";

export type SelectOption = {
  value: string;
  label: string;
  disabled?: boolean;
};

export type SelectProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "value" | "defaultValue" | "onChange"
> & {
  /** What the select is for. Without one, give `aria-label`. */
  label?: string;
  /** What the value is for, under the field. */
  hint?: ReactNode;
  /** A setting that differs from what is saved: a dot beside the label. */
  changed?: boolean;
  options: readonly SelectOption[];
  /** The `value` of the chosen option. */
  value?: string;
  defaultValue?: string;
  onValueChange?: (value: string) => void;
  /** Shown while nothing is chosen. */
  placeholder?: string;
  open?: boolean;
  defaultOpen?: boolean;
  onOpenChange?: (open: boolean) => void;
  opening?: MenuOpening;
  /** Goes on the outer element, with the label and the hint. */
  className?: string;
};

// The closed field is the text field with its value in words and a caret.
const frame =
  "flex h-control w-full min-w-[0] cursor-pointer select-none items-center gap-2 rounded-md border border-solid px-3 text-left " +
  "type-body text-text transition-colors duration-fast ease-standard " +
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent " +
  "disabled:pointer-events-none disabled:text-text-3 disabled:hover:bg-control";

export function Select({
  label,
  hint,
  changed,
  options,
  value,
  defaultValue,
  onValueChange,
  placeholder,
  open: openProp,
  defaultOpen,
  onOpenChange,
  opening,
  disabled,
  className,
  id,
  onClick,
  onKeyDown,
  "aria-label": ariaLabel,
  "aria-labelledby": ariaLabelledBy,
  ...rest
}: SelectProps) {
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  const autoId = useId();
  const fieldId = id ?? autoId;
  const listId = `${fieldId}-list`;
  const hintId = `${fieldId}-hint`;
  const anchor = useRef<HTMLButtonElement>(null);
  const [current, setCurrent] = useControlled<string | undefined>(
    value,
    defaultValue,
    (next) => onValueChange?.(next as string),
  );
  const [openState, setOpen] = useControlled(
    openProp,
    defaultOpen ?? false,
    onOpenChange,
  );
  const open = openState && !disabled;
  // A select that becomes disabled while open folds its list.
  useEffect(() => {
    if (disabled && openState) setOpen(false);
  }, [disabled, openState, setOpen]);
  // Opened with a keyboard, the focus goes to an item; by a pointer, to the list.
  const [byKeyboard, setByKeyboard] = useState(false);

  const chosen = options.find((option) => option.value === current);

  // A new value fades in; the first one is simply there.
  const shown = useRef(false);
  useEffect(() => {
    shown.current = true;
  }, []);

  const close = useCallback(
    (reason: MenuCloseReason) => {
      setOpen(false);
      if (reason !== "outside") anchor.current?.focus();
    },
    [setOpen],
  );

  return (
    <div className={cx("flex w-full min-w-[0] flex-col gap-1", className)}>
      {label ? (
        <label
          htmlFor={fieldId}
          className="type-label flex items-center gap-2 text-text-2"
        >
          {label}
          {changed ? (
            <motion.span
              // The dot pops in with the spring.
              initial={{ scale: still ? 1 : 0, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              transition={{ duration: t.base, ease: t.spring }}
              className="size-2 shrink-0 rounded-full bg-accent"
            >
              <span className="sr-only">changed</span>
            </motion.span>
          ) : null}
        </label>
      ) : null}
      <div className="relative">
        <button
          ref={anchor}
          id={fieldId}
          type="button"
          role="combobox"
          aria-haspopup="listbox"
          aria-expanded={open}
          aria-controls={open ? listId : undefined}
          aria-describedby={hint ? hintId : undefined}
          disabled={disabled}
          aria-label={ariaLabel}
          aria-labelledby={ariaLabelledBy}
          className={cx(
            frame,
            open
              ? "border-accent bg-control-hover"
              : "border-line bg-control hover:bg-control-hover",
          )}
          onClick={(event) => {
            onClick?.(event);
            setByKeyboard(event.detail === 0);
            setOpen(!open);
          }}
          onKeyDown={(event: KeyboardEvent<HTMLButtonElement>) => {
            onKeyDown?.(event);
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              setByKeyboard(true);
              setOpen(true);
            }
          }}
          {...rest}
        >
          <motion.span
            key={chosen?.value ?? "none"}
            initial={shown.current ? { opacity: 0 } : false}
            animate={{ opacity: 1 }}
            transition={{ duration: t.fast, ease: t.ease }}
            className={cx(
              "min-w-[0] flex-1 truncate",
              chosen ? undefined : "text-text-3",
            )}
          >
            {chosen?.label ?? placeholder}
          </motion.span>
          <span
            aria-hidden="true"
            className={cx(
              "flex shrink-0 [&>svg]:size-icon-sm!",
              "transition-[rotate,color] duration-fast ease-standard",
              disabled
                ? "text-text-3"
                : open
                  ? "rotate-180 text-text"
                  : "text-text-2",
            )}
          >
            <CaretDown />
          </span>
        </button>
        <MenuPopup
          id={listId}
          role="listbox"
          label={label ?? ariaLabel}
          labelledBy={label ? undefined : ariaLabelledBy}
          open={open}
          anchorRef={anchor}
          onClose={close}
          matchWidth
          scrollable
          opening={opening}
          autoFocus={byKeyboard ? "item" : "list"}
        >
          {options.map((option) => (
            <MenuItem
              key={option.value}
              chosen={option.value === current}
              disabled={option.disabled}
              onSelect={() => {
                if (!disabled) setCurrent(option.value);
              }}
            >
              {option.label}
            </MenuItem>
          ))}
        </MenuPopup>
      </div>
      {hint ? (
        <span id={hintId} className="type-caption tracking-[0]! text-text-2">
          {hint}
        </span>
      ) : null}
    </div>
  );
}
