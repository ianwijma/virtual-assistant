import type {
  ButtonHTMLAttributes,
  CSSProperties,
  HTMLAttributes,
  ReactNode,
} from "react";
import { photoStandIn } from "../avatar/Avatar";
import { Dot } from "../badge/Badge";

export type ChipKind = "label" | "accent" | "success" | "warning" | "danger";

function join(...parts: (string | false | undefined)[]) {
  return parts.filter(Boolean).join(" ");
}

// A coloured word never sits straight on glass: inside a Glass it sits on a solid ground.
const kinds: Record<ChipKind, string> = {
  label: "bg-control text-text-2",
  accent:
    "bg-accent-soft text-accent in-[[data-glass]]:[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--glass-solid)]",
  success: "bg-control text-success in-[[data-glass]]:bg-glass-solid",
  warning: "bg-control text-warning in-[[data-glass]]:bg-glass-solid",
  danger: "bg-control text-danger in-[[data-glass]]:bg-glass-solid",
};

export type ChipProps = HTMLAttributes<HTMLSpanElement> & {
  kind?: ChipKind;
  /** A status: a dot, then the word. The dot takes the chip's colour. */
  dot?: boolean;
  /** A number after the word. */
  count?: number | string;
};

/** A small round label: names a kind, shows a status or counts something. */
export function Chip({
  kind = "label",
  dot,
  count,
  className,
  children,
  ...rest
}: ChipProps) {
  return (
    <span
      className={join(
        "inline-flex h-6 items-center gap-2 whitespace-nowrap rounded-full px-3",
        "type-caption tracking-[.04em]! uppercase",
        kinds[kind],
        "[&>svg]:size-icon-sm!",
        className,
      )}
      {...rest}
    >
      {dot ? <Dot /> : null}
      {children}
      {count !== undefined ? (
        <span className="[font-weight:700]! tracking-[0]! text-text tabular-nums">
          {count}
        </span>
      ) : null}
    </span>
  );
}

export type ChoiceChipProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  /** An icon before the word. */
  icon?: ReactNode;
  /** This chip is the chosen one. */
  chosen?: boolean;
  /** Keeps its own width in a row; the others share the rest. */
  all?: boolean;
};

/** A chip that is chosen from a row of others, such as the launcher's areas. */
export function ChoiceChip({
  icon,
  chosen,
  all,
  className,
  children,
  ...rest
}: ChoiceChipProps) {
  return (
    <button
      type="button"
      aria-pressed={chosen}
      className={join(
        "inline-flex h-control-sm cursor-pointer select-none items-center gap-1 whitespace-nowrap rounded-full border-0 px-3 text-text",
        // The word keeps its weight in every state, so a row does not shift.
        "type-label [font-weight:600]! normal-case",
        // The press shrinks the chip on the spring; the colours fade on the
        // standard easing. CSS, so the pressed still can be shown in a story.
        "transition-[scale,background-color,outline-color] duration-fast ease-[var(--spring),var(--ease),var(--ease)]",
        "active:scale-[0.96] disabled:scale-[1] motion-reduce:active:scale-[1]",
        "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent",
        "[&>svg]:size-icon-sm!",
        chosen
          ? "bg-accent-soft hover:bg-[color-mix(in_srgb,var(--accent)_22%,transparent)] active:bg-[color-mix(in_srgb,var(--accent)_22%,transparent)]"
          : "bg-control hover:bg-control-hover active:bg-control-hover",
        "disabled:pointer-events-none disabled:text-text-3",
        all && "flex-none! px-3!",
        className,
      )}
      {...rest}
    >
      {icon}
      {children}
    </button>
  );
}

/** A row of chips that share the width. */
export function ChipRow({
  className,
  ...rest
}: HTMLAttributes<HTMLFieldSetElement>) {
  return (
    <fieldset
      className={join(
        "m-[0] flex min-w-[0] gap-1 border-0 p-[0]",
        "[&>*]:min-w-[0] [&>*]:flex-1 [&>*]:justify-center [&>*]:overflow-hidden [&>*]:px-2",
        className,
      )}
      {...rest}
    />
  );
}

export type PersonChipProps = HTMLAttributes<HTMLSpanElement> & {
  name: string;
  /** The initial in the ring, when there is no photo. */
  initial?: string;
  /** A photo: its address, or `true` for the stand-in. */
  photo?: string | boolean;
  /** The chip was touched: a ring around it. */
  touched?: boolean;
};

/**
 * A person: their own small ring and their name. It does not hold the avatar,
 * which would not fit the chip's height. Put the person's accent class on it.
 */
export function PersonChip({
  name,
  initial,
  photo,
  touched,
  className,
  ...rest
}: PersonChipProps) {
  const ground: CSSProperties = photo
    ? {
        background:
          typeof photo === "string"
            ? `center / cover no-repeat url("${photo}")`
            : photoStandIn,
        backgroundClip: "padding-box",
      }
    : {};
  return (
    <span
      className={join(
        "inline-flex h-[calc(var(--control-h-sm)+var(--s-1))] items-center gap-2 whitespace-nowrap rounded-full bg-glass-solid pr-3 pl-1 text-text",
        "type-label [font-weight:600]! normal-case",
        touched &&
          "outline-solid outline-accent outline-focus outline-offset-focus",
        className,
      )}
      {...rest}
    >
      <span
        aria-hidden="true"
        className={join(
          "box-border grid size-[calc(var(--control-h-sm)-var(--s-1))] flex-none place-items-center rounded-full",
          "border-[length:calc(var(--s-1)/2)] border-solid border-accent bg-accent-soft text-text",
          "type-caption [font-weight:600]! tracking-[0]! normal-case",
          photo && "text-[0px]!",
        )}
        style={ground}
      >
        {photo ? null : initial}
      </span>
      {name}
    </span>
  );
}
