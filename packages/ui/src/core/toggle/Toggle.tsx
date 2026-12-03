import type { ButtonHTMLAttributes } from "react";
import { cx, useControlled } from "../shared/hooks";

export type ToggleProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "onChange" | "value" | "defaultValue"
> & {
  checked?: boolean;
  defaultChecked?: boolean;
  onCheckedChange?: (checked: boolean) => void;
};

// Sizes follow toggle.css: roomy 44 by 26 with a knob of 20, compact 34 by 20
// with a knob of 14, and 3 of space round the knob. They are local variables.
// The knob travels the track less its own width and the space at both ends.
const track =
  "group/toggle relative block flex-none cursor-pointer rounded-full border-0 p-[0] " +
  "[--toggle-w:44px] [--toggle-h:26px] [--toggle-knob:20px] [--toggle-gap:3px] " +
  "in-[.compact]:[--toggle-w:34px] in-[.compact]:[--toggle-h:20px] in-[.compact]:[--toggle-knob:14px] " +
  "[--toggle-travel:calc(var(--toggle-w)-var(--toggle-knob)-var(--toggle-gap)*2)] " +
  "h-[var(--toggle-h)] w-[var(--toggle-w)] " +
  "transition-colors duration-base ease-standard " +
  "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent";

const colours = {
  off: "bg-control-hover hover:bg-[color-mix(in_srgb,var(--control-hover)_70%,var(--text)_30%)]",
  on: "bg-accent hover:bg-[color-mix(in_srgb,var(--accent)_88%,var(--text))]",
  // Disabled looks the same whatever its use, with a dimmer knob.
  offDisabled: "pointer-events-none bg-control",
  onDisabled:
    "pointer-events-none bg-[color-mix(in_srgb,var(--accent)_30%,transparent)]",
};

// The knob widens while pressed, inside the track: its far edge stays put.
const knobBase =
  "absolute top-[var(--toggle-gap)] left-[var(--toggle-gap)] block h-[var(--toggle-knob)] w-[var(--toggle-knob)] rounded-full " +
  "[transition:translate_var(--t-base)_var(--spring),width_var(--t-fast)_var(--ease),background-color_var(--t-base)_var(--ease)] " +
  // With reduced motion the knob snaps: only the colour fades.
  "motion-reduce:[transition-property:background-color] in-[.reduced-motion]:[transition-property:background-color]";

const knobs = {
  off:
    "bg-glass-solid shadow-control group-active/toggle:w-[calc(var(--toggle-knob)+var(--s-1))] " +
    "motion-reduce:group-active/toggle:w-[var(--toggle-knob)] in-[.reduced-motion]:group-active/toggle:w-[var(--toggle-knob)]",
  on:
    "bg-on-accent shadow-control translate-x-[var(--toggle-travel)] " +
    "group-active/toggle:w-[calc(var(--toggle-knob)+var(--s-1))] " +
    "group-active/toggle:translate-x-[calc(var(--toggle-travel)-var(--s-1))] " +
    "motion-reduce:group-active/toggle:w-[var(--toggle-knob)] in-[.reduced-motion]:group-active/toggle:w-[var(--toggle-knob)] " +
    "motion-reduce:group-active/toggle:translate-x-[var(--toggle-travel)] in-[.reduced-motion]:group-active/toggle:translate-x-[var(--toggle-travel)]",
  offDisabled: "bg-text-3",
  onDisabled:
    "translate-x-[var(--toggle-travel)] bg-[color-mix(in_srgb,var(--on-accent)_70%,transparent)]",
};

/** Turns one setting on or off. The change takes hold at once. */
export function Toggle({
  checked,
  defaultChecked = false,
  onCheckedChange,
  disabled,
  className,
  onClick,
  ...rest
}: ToggleProps) {
  const [on, setOn] = useControlled(checked, defaultChecked, onCheckedChange);
  const state = `${on ? "on" : "off"}${disabled ? "Disabled" : ""}` as
    | "on"
    | "off"
    | "onDisabled"
    | "offDisabled";
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      disabled={disabled}
      className={cx(track, colours[state], className)}
      onClick={(event) => {
        onClick?.(event);
        if (!event.defaultPrevented) setOn(!on);
      }}
      {...rest}
    >
      <span aria-hidden className={cx(knobBase, knobs[state])} />
    </button>
  );
}
