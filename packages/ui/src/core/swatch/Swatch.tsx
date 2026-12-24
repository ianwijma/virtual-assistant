import { Check, Plus } from "@heem/assets/icons";
import type {
  ButtonHTMLAttributes,
  CSSProperties,
  HTMLAttributes,
  KeyboardEvent,
  ReactNode,
} from "react";
import { useLayoutEffect, useRef } from "react";
import { cx } from "../shared/hooks";
import { onAccentCss } from "../shared/on-accent";
import { radioKeyTarget, radioTabStop } from "../shared/radio-group";

export type SwatchSize = "regular" | "small" | "dot" | "pair";

export type SwatchProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "children" | "color"
> & {
  /** One of the accents by name, such as "tide" or "ember". */
  accent?: string;
  /** The two colours of an accent of one's own, as CSS colours. */
  colors?: [string, string];
  /** Regular for a picker, small for a grid of pairs, a dot beside a word. `pair` is the grid's own. */
  size?: SwatchSize;
  /** The chosen one of a row carries a small tick on its corner. */
  chosen?: boolean;
  /** The swatch for an own colour: a ring of hues with a plus. */
  own?: boolean;
  /** What the badge's ring is cut out of: glass (the default) or a plain surface. */
  ground?: "glass" | "plain";
  /** The name under the swatch. */
  label?: ReactNode;
};

// A circle split on the diagonal into the two colours of its accent. The
// size is the local variable --sw (32 roomy, 24 compact); the badge, --tk, is
// half of it and never under 12.
const circle =
  "relative flex-none rounded-full border-0 p-[0] " +
  "[--tk:max(calc(var(--sw)*.5),var(--s-3))] " +
  "[box-shadow:inset_0_0_0_1px_var(--line)] " +
  "[transition:scale_var(--t-fast)_var(--spring)] " +
  "outline-hidden hover:scale-110 active:scale-[.92] " +
  "motion-reduce:hover:scale-100 motion-reduce:active:scale-100 " +
  "in-[.reduced-motion]:hover:scale-100 in-[.reduced-motion]:active:scale-100 " +
  // The focus ring stands at the usual gap, and runs behind the badge.
  "focus-visible:[box-shadow:inset_0_0_0_1px_var(--line),0_0_0_var(--focus-gap)_var(--sw-ground),0_0_0_calc(var(--focus-gap)+var(--focus-ring))_var(--accent)] " +
  "disabled:pointer-events-none disabled:opacity-40";

const twoColours =
  "block cursor-pointer [background:linear-gradient(135deg,var(--accent)_50%,var(--accent-2)_50%)]";

const sizes: Record<SwatchSize, string> = {
  regular: "[--sw:32px] in-[.compact]:[--sw:24px] size-[var(--sw)]",
  small:
    "[--sw:32px] in-[.compact]:[--sw:24px] size-[calc(var(--sw)*.75)] [--tk:var(--s-3)]",
  pair: "[--sw:var(--pw,26px)] size-[var(--sw)]",
  dot: "size-3",
};

// The ring of hues is every colour, so it is not made from the accents.
const ownRing =
  "grid cursor-pointer place-items-center text-text [--rainbow:conic-gradient(in_oklch_longer_hue,oklch(.78_.15_0),oklch(.78_.15_0))] " +
  "[background:radial-gradient(circle_closest-side,var(--sw-ground)_calc(100%-var(--s-1)),transparent_calc(100%-var(--s-1))),var(--rainbow)] " +
  "[&>svg]:size-icon-sm!";

// The tick badge: cut out of the swatch by a ring of the ground, out of the
// flow, so it takes no room. It pops on with the spring and leaves quicker.
const badge =
  "pointer-events-none absolute grid size-[var(--tk)] place-items-center rounded-full bg-accent text-on-accent " +
  "top-[calc(14.6%-var(--tk)/2)] right-[calc(14.6%-var(--tk)/2)] " +
  "[box-shadow:0_0_0_var(--focus-gap)_var(--sw-ground)] [&>svg]:size-[62%]!";
const badgeOn =
  "scale-100 opacity-100 [transition:scale_var(--t-base)_var(--spring),opacity_var(--t-fast)_var(--ease)]";
const badgeOff =
  "scale-0 opacity-0 [transition:scale_var(--t-fast)_var(--ease),opacity_var(--t-fast)_var(--ease)] " +
  "motion-reduce:scale-100 in-[.reduced-motion]:scale-100";

/** A circle in the two colours of an accent. One in a row is chosen. */
export function Swatch({
  accent,
  colors,
  size = "regular",
  chosen = false,
  own = false,
  ground = "glass",
  label,
  className,
  style,
  ...rest
}: SwatchProps) {
  const colourStyle: CSSProperties | undefined = colors
    ? ({
        "--accent": colors[0],
        "--accent-2": colors[1],
        "--on-accent": onAccentCss(colors[0]),
      } as CSSProperties)
    : undefined;
  const classes = cx(
    sizes[size],
    ground === "plain"
      ? "[--sw-ground:var(--bg)]"
      : "[--sw-ground:var(--glass-solid)]",
    accent && `accent-${accent}`,
  );
  // The dot only names an accent: it is never chosen, and cannot be touched.
  if (size === "dot") {
    return (
      <span
        aria-hidden
        className={cx(
          circle,
          classes,
          twoColours,
          "pointer-events-none",
          className,
        )}
        style={{ ...colourStyle, ...style }}
      />
    );
  }
  const swatch = (
    // biome-ignore lint/a11y/useSemanticElements: a button that is one choice of a radio group
    <button
      type="button"
      role="radio"
      aria-checked={chosen}
      className={cx(
        circle,
        classes,
        own ? ownRing : twoColours,
        label === undefined && className,
      )}
      style={{ ...colourStyle, ...style }}
      {...rest}
    >
      {own ? <Plus /> : null}
      <span aria-hidden className={cx(badge, chosen ? badgeOn : badgeOff)}>
        <Check weight="bold" />
      </span>
    </button>
  );
  if (label === undefined) return swatch;
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the button inside is the control
    <label
      className={cx(
        "type-label flex cursor-pointer flex-col items-center gap-2",
        chosen ? "text-text [font-weight:600]!" : "text-text-2",
        className,
      )}
    >
      {swatch}
      <span>{label}</span>
    </label>
  );
}

// The swatches are the radios of the group, wherever they sit inside it. The
// group keeps one Tab stop (the chosen one, or the first enabled) and moves
// the choice with the arrow keys, Home and End.
function useRadioGroupKeys({ onKeyDown }: HTMLAttributes<HTMLDivElement>) {
  const root = useRef<HTMLDivElement>(null);
  const radios = () =>
    Array.from(
      root.current?.querySelectorAll<HTMLButtonElement>('[role="radio"]') ?? [],
    );
  // Runs after every render, as the swatches are the children of the owner.
  useLayoutEffect(() => {
    const all = radios();
    const off = all.map((radio) => radio.disabled);
    const stop = radioTabStop(
      off,
      all.findIndex((radio) => radio.getAttribute("aria-checked") === "true"),
    );
    all.forEach((radio, index) => {
      radio.tabIndex = index === stop ? 0 : -1;
    });
  });
  function move(event: KeyboardEvent<HTMLDivElement>) {
    onKeyDown?.(event);
    if (event.defaultPrevented) return;
    const all = radios();
    const from = all.indexOf(event.target as HTMLButtonElement);
    if (from < 0) return;
    const to = radioKeyTarget(
      event.key,
      all.map((radio) => radio.disabled),
      from,
    );
    if (to === null) return;
    event.preventDefault();
    all[to]?.focus();
    all[to]?.click();
  }
  return { ref: root, onKeyDown: move };
}

/** A row of swatches, each with its name. */
export function SwatchRow({
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement>) {
  const keys = useRadioGroupKeys(rest);
  return (
    <div
      role="radiogroup"
      className={cx("flex flex-wrap gap-4 px-2 pt-2 pb-1", className)}
      {...rest}
      {...keys}
    />
  );
}

/** A grid of ready pairs of colours, six across. */
export function SwatchPairs({
  className,
  ...rest
}: HTMLAttributes<HTMLDivElement>) {
  const keys = useRadioGroupKeys(rest);
  return (
    <div
      role="radiogroup"
      className={cx(
        "grid grid-cols-[repeat(6,var(--pw))] justify-start gap-x-4 gap-y-3 p-2 " +
          "[--pw:26px] in-[.compact]:[--pw:20px]",
        className,
      )}
      {...rest}
      {...keys}
    />
  );
}

export type ColourWellProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "children" | "value"
> & {
  /** The colour as hex, such as #5B43E0. It is shown and drawn as the square. */
  value: string;
  /** The value is not a colour. The square is drawn empty, with a ring. */
  error?: boolean;
};

/** The small square of one colour with its value. A touch opens the colour wheel. */
export function ColourWell({
  value,
  error = false,
  disabled,
  className,
  ...rest
}: ColourWellProps) {
  return (
    <button
      type="button"
      disabled={disabled}
      aria-invalid={error || undefined}
      className={cx(
        "flex h-control w-full min-w-[0] cursor-pointer items-center gap-2 rounded-sm border border-solid bg-control px-3 type-label text-text " +
          "outline-solid outline-transparent outline-focus outline-offset-focus " +
          "transition-colors duration-fast ease-standard " +
          "hover:bg-control-hover focus-visible:border-accent focus-visible:outline-accent " +
          "disabled:pointer-events-none disabled:text-text-3",
        error ? "border-danger" : "border-line",
        className,
      )}
      {...rest}
    >
      <span
        aria-hidden
        className={cx(
          "size-icon flex-none rounded-xs",
          error
            ? "[box-shadow:inset_0_0_0_var(--focus-ring)_var(--danger)]"
            : "[box-shadow:inset_0_0_0_1px_var(--line)]",
          disabled && "opacity-40",
        )}
        style={{ background: error ? "transparent" : value }}
      />
      <span
        className={cx(
          "type-mono min-w-[0] flex-1 text-left",
          disabled ? "text-text-3" : "text-text-2",
        )}
      >
        {value}
      </span>
    </button>
  );
}
