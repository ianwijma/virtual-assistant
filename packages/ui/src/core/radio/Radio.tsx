import {
  createContext,
  type HTMLAttributes,
  type InputHTMLAttributes,
  type ReactNode,
  useContext,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { chosenIndexOf } from "../shared/radio-group";
import {
  cx,
  useChosenBox,
  useControlled,
  useIsReducedMotion,
} from "../shared/hooks";

const focusRing =
  "outline-solid outline-transparent outline-focus outline-offset-focus";

// ---------------------------------------------------------------- the radio

// The ring is the input itself. A chosen one has a thick ring in the accent
// that closes in to a dot. Inside a choice the row takes the hover, the press
// and the focus ring, so the radio follows the row.
const ringBase =
  "size-icon-sm flex-none appearance-none rounded-full border-solid bg-transparent " +
  "border-[length:var(--focus-ring)] border-text-3 " +
  "checked:border-[length:calc(var(--icon-sm)*.28)] checked:border-accent " +
  "[transition:border-width_var(--t-base)_var(--spring),border-color_var(--t-fast)_var(--ease),scale_var(--t-fast)_var(--spring)] " +
  "disabled:pointer-events-none disabled:border-line " +
  "disabled:checked:border-[color-mix(in_srgb,var(--accent)_30%,transparent)]";
const ringAlone =
  `${focusRing} focus-visible:outline-accent ` +
  "hover:border-text-2 checked:hover:border-accent active:scale-[.88] " +
  "motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1]";
const ringInRow =
  "group-hover/choice:border-text-2 group-hover/choice:checked:border-accent group-active/choice:scale-[.88] " +
  "motion-reduce:group-active/choice:scale-[1] in-[.reduced-motion]:group-active/choice:scale-[1]";

export type RadioProps = Omit<InputHTMLAttributes<HTMLInputElement>, "type">;

/** The ring that chooses one of several. Use it with a title that can be touched. */
export function Radio({ className, ...rest }: RadioProps) {
  return (
    <input
      type="radio"
      className={cx(ringBase, ringAlone, className)}
      {...rest}
    />
  );
}

// ---------------------------------------------------------------- the group

type GroupState = {
  name: string;
  value: string | undefined;
  choose: (value: string) => void;
  disabled: boolean;
  sliding: boolean;
};

const GroupContext = createContext<GroupState | null>(null);

function useGroup(part: string): GroupState {
  const state = useContext(GroupContext);
  if (!state) throw new Error(`${part} goes inside a RadioGroup`);
  return state;
}

export type RadioGroupProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "onChange" | "defaultValue"
> & {
  value?: string;
  defaultValue?: string;
  onValueChange?: (value: string) => void;
  /** The name of the radios, for a form. */
  name?: string;
  disabled?: boolean;
  /** One ground slides from the old row to the new one. On by default. */
  slide?: boolean;
};

/** A group of choices or cards. Exactly one is chosen. */
export function RadioGroup({
  value,
  defaultValue,
  onValueChange,
  name,
  disabled = false,
  slide = true,
  className,
  children,
  ...rest
}: RadioGroupProps) {
  const own = useId();
  const [kept, choose] = useControlled<string | undefined>(
    value,
    defaultValue,
    onValueChange as ((next: string | undefined) => void) | undefined,
  );
  const reduced = useIsReducedMotion();
  const sliding = slide && !reduced;
  const group = useRef<HTMLDivElement>(null);
  // One is always chosen. An uncontrolled group with no chosen value, or whose
  // chosen value is gone, takes its first enabled choice. The choices are read
  // from the page after each commit, as they are the group's children.
  const [fallback, setFallback] = useState<string | undefined>(undefined);
  useLayoutEffect(() => {
    const inputs = Array.from(
      group.current?.querySelectorAll<HTMLInputElement>(
        "input[data-choice-input]",
      ) ?? [],
    );
    const index = chosenIndexOf(
      inputs.map((input) => input.value),
      inputs.map((input) => input.hasAttribute("data-choice-off")),
      kept,
      value !== undefined,
    );
    const keptPresent =
      kept !== undefined && inputs.some((i) => i.value === kept);
    const next = keptPresent ? undefined : inputs[index]?.value;
    setFallback((current) => (current === next ? current : next));
  });
  const chosen =
    value === undefined && fallback !== undefined ? fallback : kept;
  const box = useChosenBox(group, "[data-choice][data-chosen]");
  return (
    <GroupContext.Provider
      value={{
        name: name ?? own,
        value: chosen,
        choose: (next) => choose(next),
        disabled,
        sliding,
      }}
    >
      <div
        ref={group}
        role="radiogroup"
        aria-disabled={disabled || undefined}
        className={cx(
          "relative flex w-full flex-col gap-1 text-left",
          className,
        )}
        {...rest}
      >
        {sliding && box ? (
          <span
            aria-hidden
            className="pointer-events-none absolute inset-x-[0] top-[0] z-0 rounded-md bg-accent-soft [transition:transform_var(--t-base)_var(--spring),height_var(--t-base)_var(--spring)]"
            style={{ height: box.height, transform: `translateY(${box.y}px)` }}
          />
        ) : null}
        {children}
      </div>
    </GroupContext.Provider>
  );
}

// ---------------------------------------------------------------- the choice

export type ChoiceProps = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  | "type"
  | "title"
  | "value"
  | "name"
  | "checked"
  | "defaultChecked"
  | "onChange"
> & {
  value: string;
  title: ReactNode;
  /** The second line, that says what the choice means. */
  description?: ReactNode;
};

const choiceBase =
  `group/choice relative z-[1] flex min-h-[calc(var(--row-h)+var(--s-2))] min-w-[0] cursor-pointer select-none items-center gap-3 rounded-md px-pad py-2 text-text ${focusRing} ` +
  "has-[:focus-visible]:outline-accent transition-colors duration-fast ease-standard " +
  "has-[:disabled]:pointer-events-none";

function choiceGround(chosen: boolean, sliding: boolean, disabled: boolean) {
  if (disabled) return "bg-transparent";
  if (chosen) {
    return sliding
      ? "bg-transparent"
      : "bg-accent-soft active:bg-[color-mix(in_srgb,var(--accent)_20%,transparent)]";
  }
  return "hover:bg-control active:bg-control-hover";
}

/** A row that carries one of several answers: a radio, a title, a second line. */
export function Choice({
  value,
  title,
  description,
  disabled,
  className,
  ...rest
}: ChoiceProps) {
  const group = useGroup("Choice");
  const off = disabled || group.disabled;
  const chosen = group.value === value;
  return (
    <label
      data-choice=""
      data-chosen={chosen ? "" : undefined}
      className={cx(
        choiceBase,
        choiceGround(chosen, group.sliding, !!off),
        className,
      )}
    >
      <input
        type="radio"
        name={group.name}
        value={value}
        checked={chosen}
        disabled={off}
        onChange={() => group.choose(value)}
        data-choice-input=""
        data-choice-off={disabled ? "" : undefined}
        className={cx(ringBase, ringInRow, "focus-visible:outline-hidden")}
        {...rest}
      />
      <span className="flex min-w-[0] flex-1 flex-col gap-[2px]">
        <span className={cx("type-body-strong", off && "text-text-3")}>
          {title}
        </span>
        {description ? (
          <span
            className={cx("type-label", off ? "text-text-3" : "text-text-2")}
          >
            {description}
          </span>
        ) : null}
      </span>
    </label>
  );
}

// ------------------------------------------------------------------ the card

const cardBase =
  `relative flex min-w-[0] cursor-pointer select-none flex-col gap-1 rounded-lg p-pad text-left text-text ${focusRing} ` +
  "[background:var(--surface-tint),var(--surface)] transition-colors duration-fast ease-standard " +
  "has-[:focus-visible]:outline-accent has-[:disabled]:pointer-events-none " +
  // The outline is drawn on top of a box that keeps its size.
  "after:pointer-events-none after:absolute after:inset-[0] after:rounded-[inherit] after:border after:border-solid after:content-[''] " +
  "after:[transition:border-color_var(--t-fast)_var(--ease),border-width_var(--t-fast)_var(--ease)]";

function cardOutline(chosen: boolean, disabled: boolean) {
  if (chosen) {
    return cx(
      "after:border-[length:var(--focus-ring)]",
      disabled
        ? "after:border-[color-mix(in_srgb,var(--accent)_30%,transparent)]"
        : "after:border-accent",
    );
  }
  return cx("after:border-line", !disabled && "hover:after:border-text-3");
}

/** A choice drawn as a card. It has no radio: the chosen card shows an outline in the accent. */
export function ChoiceCard({
  value,
  title,
  description,
  disabled,
  className,
  ...rest
}: ChoiceProps) {
  const group = useGroup("ChoiceCard");
  const off = disabled || group.disabled;
  const chosen = group.value === value;
  return (
    <label
      data-chosen={chosen ? "" : undefined}
      className={cx(
        cardBase,
        cardOutline(chosen, !!off),
        !off && "active:[background:var(--control-hover)]",
        className,
      )}
    >
      <input
        type="radio"
        name={group.name}
        value={value}
        checked={chosen}
        disabled={off}
        onChange={() => group.choose(value)}
        data-choice-input=""
        data-choice-off={disabled ? "" : undefined}
        className="sr-only"
        {...rest}
      />
      <span className={cx("type-body-strong", off && "text-text-3")}>
        {title}
      </span>
      {description ? (
        <span className={cx("type-label", off ? "text-text-3" : "text-text-2")}>
          {description}
        </span>
      ) : null}
    </label>
  );
}
