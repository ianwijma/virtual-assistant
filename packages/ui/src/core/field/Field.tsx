import { ArrowUp, Check, Copy, X } from "@heem/assets/icons";
import { AnimatePresence, type HTMLMotionProps, motion } from "motion/react";
import {
  type ChangeEvent,
  type InputHTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
  type TextareaHTMLAttributes,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { useMotionTokens } from "../../motion";
import { Button } from "../button/Button";
import { cx as join, useIsReducedMotion } from "../shared/hooks";

// One state for both controlled and uncontrolled use.
function useValue(value: string | undefined, defaultValue: string | undefined) {
  const [inner, setInner] = useState(defaultValue ?? "");
  return [value ?? inner, setInner] as const;
}

/** The one red line under a field. It slides down and fades in. */
export function FieldMessage({
  className,
  children,
  ...rest
}: Omit<HTMLMotionProps<"span">, "children"> & {
  children?: ReactNode;
}) {
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  return (
    <motion.span
      role="alert"
      initial={{ opacity: 0, y: reduced ? 0 : -8 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{
        opacity: 0,
        y: reduced ? 0 : -4,
        transition: { duration: t.fast, ease: t.ease },
      }}
      transition={{ duration: t.base, ease: t.ease }}
      // On glass a coloured word keeps a solid ground.
      className={join(
        "type-label text-danger [font-weight:600]!",
        "[[data-glass]_&]:self-start [[data-glass]_&]:rounded-xs [[data-glass]_&]:bg-glass-solid [[data-glass]_&]:px-2",
        className,
      )}
      {...rest}
    >
      {children}
    </motion.span>
  );
}

export type FieldSize = "regular" | "small";

export type FieldProps = Omit<
  InputHTMLAttributes<HTMLInputElement> &
    TextareaHTMLAttributes<HTMLTextAreaElement>,
  "size" | "value" | "defaultValue" | "onChange" | "type"
> & {
  /** What the field is for. Without one, give `aria-label`. */
  label?: string;
  /** What the value is for, under the field. */
  hint?: ReactNode;
  /** One line that says what is wrong. It turns the field to the error look. */
  message?: ReactNode;
  /** Mark the field as in error even without a message. */
  error?: boolean;
  /** A setting that differs from what is saved: a dot beside the label. */
  changed?: boolean;
  size?: FieldSize;
  /** An icon before the value. */
  icon?: ReactNode;
  /** A unit after a number. The number is aligned to the right. */
  unit?: string;
  /** `password` gets a Show and Hide button. */
  type?: "text" | "password" | "number" | "email" | "url" | "tel";
  /** The same field grown taller. It grows with its text, up to eight lines. */
  multiline?: boolean;
  /** A clear button at the end, shown while there is a value. */
  clearable?: boolean;
  onClear?: () => void;
  /** A read-only value gets a copy button at its end. */
  copyable?: boolean;
  /** Shows the Copied state; left out, it follows a press for a moment. */
  copied?: boolean;
  value?: string;
  defaultValue?: string;
  onChange?: (
    event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>,
  ) => void;
  /** Goes on the outer element, with the label and the hint. */
  className?: string;
};

const iconSlot = "shrink-0 text-text-2 [&>svg]:size-icon-sm!";
const iconButton = "w-control-sm -mr-1 px-[0]!";

export function Field({
  label,
  hint,
  message,
  error,
  changed,
  size = "regular",
  icon,
  unit,
  type = "text",
  multiline,
  clearable,
  onClear,
  copyable,
  copied: copiedShown,
  value,
  defaultValue,
  onChange,
  disabled,
  readOnly,
  className,
  id,
  ...rest
}: FieldProps) {
  const t = useMotionTokens();
  const still = useIsReducedMotion();
  const autoId = useId();
  const inputId = id ?? autoId;
  const noteId = `${inputId}-note`;
  const [current, setCurrent] = useValue(value, defaultValue);
  const [revealed, setRevealed] = useState(false);
  const [justCopied, setJustCopied] = useState(false);
  const copyTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(copyTimer.current), []);

  const failed = error || Boolean(message);
  const note = message ? null : hint;
  const isPassword = type === "password";
  const isNumber = type === "number" || Boolean(unit);
  const showCopied = copiedShown ?? justCopied;

  const copy = () => {
    void navigator.clipboard?.writeText(current);
    setJustCopied(true);
    clearTimeout(copyTimer.current);
    copyTimer.current = setTimeout(() => setJustCopied(false), 1600);
  };

  const ground = readOnly
    ? "border-dashed bg-transparent"
    : "border-solid bg-control hover:bg-control-hover";
  const frame = join(
    "flex w-full min-w-[0] items-center gap-2 border type-body text-text caret-accent",
    "outline-solid outline-transparent outline-focus outline-offset-focus focus-within:outline-accent",
    "transition-colors duration-fast ease-standard",
    failed ? "border-danger" : "border-line",
    ground,
    disabled && "pointer-events-none text-text-3 hover:bg-control",
    multiline
      ? "h-auto min-h-[calc(var(--control-h)*2)] items-start rounded-md p-3"
      : size === "small"
        ? "h-control-sm rounded-sm px-2"
        : "h-control rounded-md px-3",
  );

  const inputClass = join(
    "min-w-[0] flex-1 bg-transparent text-ellipsis outline-none placeholder:text-text-3",
    isNumber && "text-right [font-variant-numeric:tabular-nums]!",
    isPassword && !revealed && "tracking-[.15em]",
  );

  const common = {
    id: inputId,
    disabled,
    readOnly,
    value: current,
    "aria-invalid": failed || undefined,
    "aria-describedby": message || hint ? noteId : undefined,
    onChange: (event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => {
      setCurrent(event.target.value);
      onChange?.(event);
    },
  };

  const hasClear = clearable && !readOnly && !disabled && current !== "";

  return (
    <div className={join("flex w-full min-w-[0] flex-col gap-1", className)}>
      {label ? (
        <label
          htmlFor={inputId}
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
      <div className={frame}>
        {icon && !multiline ? <span className={iconSlot}>{icon}</span> : null}
        {multiline ? (
          <textarea
            {...(rest as TextareaHTMLAttributes<HTMLTextAreaElement>)}
            {...common}
            // It grows with its text up to eight lines, then scrolls inside.
            className={join(
              inputClass,
              "field-sizing-content max-h-[8lh] min-h-[calc(var(--control-h)*2_-_var(--s-3)*2_-_2px)] resize-none overflow-y-auto whitespace-pre-wrap",
            )}
          />
        ) : (
          <input
            {...(rest as InputHTMLAttributes<HTMLInputElement>)}
            {...common}
            type={isPassword && revealed ? "text" : isNumber ? "text" : type}
            inputMode={isNumber ? "decimal" : undefined}
            className={inputClass}
          />
        )}
        {unit ? (
          <span className="whitespace-nowrap text-text-2">{unit}</span>
        ) : null}
        {hasClear ? (
          <Button
            kind="quiet"
            size="small"
            aria-label="Clear"
            icon={<X />}
            className={iconButton}
            onClick={() => {
              setCurrent("");
              onClear?.();
            }}
          />
        ) : null}
        {isPassword && !readOnly ? (
          <Button
            kind="quiet"
            size="small"
            className="-mr-2"
            aria-pressed={revealed}
            aria-label={revealed ? "Hide password" : "Show password"}
            onClick={() => setRevealed((shown) => !shown)}
          >
            {revealed ? "Hide" : "Show"}
          </Button>
        ) : null}
        {readOnly && copyable ? (
          <Button
            kind="quiet"
            size="small"
            aria-label={showCopied ? "Copied" : "Copy"}
            title="Copy"
            icon={showCopied ? <Check /> : <Copy />}
            className={iconButton}
            onClick={copy}
          />
        ) : null}
      </div>
      <AnimatePresence initial={false}>
        {message ? (
          <FieldMessage key="message" id={noteId}>
            {message}
          </FieldMessage>
        ) : null}
      </AnimatePresence>
      {note ? (
        <span id={noteId} className="type-caption tracking-[0]! text-text-2">
          {note}
        </span>
      ) : null}
    </div>
  );
}

export type MessageFieldProps = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "value" | "defaultValue" | "onChange" | "type"
> & {
  value?: string;
  defaultValue?: string;
  onChange?: (event: ChangeEvent<HTMLInputElement>) => void;
  /** Called with the words when the send button or Enter is pressed. */
  onSend?: (text: string) => void;
};

/**
 * The message field of the chat bar: round ends, no label, the send button in
 * the accent at its end. Put it in a glass pill for the bar.
 */
export function MessageField({
  value,
  defaultValue,
  onChange,
  onSend,
  disabled,
  className,
  placeholder = "Type a message…",
  "aria-label": ariaLabel,
  ...rest
}: MessageFieldProps) {
  const t = useMotionTokens();
  const reduced = useIsReducedMotion();
  const [current, setCurrent] = useValue(value, defaultValue);
  const [leaving, setLeaving] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const ready = current.trim() !== "" && !disabled && !leaving;

  // The words leave the field, then they are sent and the field is emptied.
  const send = () => {
    if (!ready) return;
    const text = current;
    const finish = () => {
      onSend?.(text);
      setCurrent("");
      setLeaving(false);
    };
    if (reduced) return finish();
    setLeaving(true);
    timer.current = setTimeout(finish, t.fast * 1000);
  };

  return (
    <div
      className={join(
        "flex h-control w-full min-w-[0] items-center gap-2 rounded-full border border-solid border-line bg-control",
        "pr-[calc((var(--control-h)_-_var(--control-h-sm))/2)] pl-4 type-body text-text caret-accent",
        "outline-solid outline-transparent outline-focus outline-offset-focus focus-within:outline-accent",
        "transition-colors duration-fast ease-standard hover:bg-control-hover",
        disabled && "pointer-events-none text-text-3",
        className,
      )}
    >
      <input
        {...rest}
        type="text"
        value={current}
        disabled={disabled}
        placeholder={placeholder}
        aria-label={ariaLabel ?? placeholder}
        enterKeyHint="send"
        onChange={(event) => {
          setCurrent(event.target.value);
          onChange?.(event);
        }}
        onKeyDown={(event: KeyboardEvent<HTMLInputElement>) => {
          rest.onKeyDown?.(event);
          if (event.key === "Enter" && !event.nativeEvent.isComposing) {
            event.preventDefault();
            send();
          }
        }}
        className={join(
          "min-w-[0] flex-1 bg-transparent text-ellipsis outline-none placeholder:text-text-3",
          "transition-[opacity,translate] duration-fast ease-standard",
          leaving &&
            "translate-x-2 opacity-[0] motion-reduce:translate-x-[0px] in-[.reduced-motion]:translate-x-[0px]",
        )}
      />
      <button
        type="button"
        aria-label="Send"
        disabled={!ready}
        onClick={send}
        className={join(
          "grid size-control-sm shrink-0 cursor-pointer place-items-center rounded-full bg-accent text-on-accent",
          // Pressed, it gives a little with the spring.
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
  );
}
