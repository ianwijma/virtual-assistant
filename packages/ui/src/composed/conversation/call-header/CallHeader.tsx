import { CaretDown, UserCircle } from "@heem/assets/icons";
import type {
  ButtonHTMLAttributes,
  CSSProperties,
  HTMLAttributes,
} from "react";
import { photoStandIn } from "../../../core/avatar/Avatar";
import { Dot } from "../../../core/badge/Badge";
import { MenuButton, MenuItem } from "../../../core/menu/Menu";
import { cx as join } from "../../../core/shared/hooks";
import { type CallState, callStateLine } from "./callState";

export type { CallState } from "./callState";

export type CallPerson = {
  name: string;
  /** The initial in the ring, when there is no photo. */
  initial?: string;
  /** A photo: its address, or `true` for the stand-in. */
  photo?: string | boolean;
  /** The person's accent class (`accent-ember` ...). The device takes it while the call lasts. */
  accent?: string;
};

export type CallStateLineProps = HTMLAttributes<HTMLSpanElement> & {
  state: CallState;
  /** The length of the call, such as 02:14. Only Listening shows it. */
  time?: string;
};

/** A small dot, then the words. The time is in figures of one width. */
export function CallStateLine({
  state,
  time,
  className,
  ...rest
}: CallStateLineProps) {
  const line = callStateLine(state, time);
  return (
    <span
      className={join(
        "inline-flex items-center gap-2 whitespace-nowrap type-label text-text-2",
        className,
      )}
      {...rest}
    >
      <Dot kind={line.dot} />
      <span>
        {line.word}
        {line.time ? (
          <>
            {" · "}
            <span className="tabular-nums">{line.time}</span>
          </>
        ) : null}
      </span>
    </span>
  );
}

// The ground of the words over a photo: the small glass of the word under a round button.
const photoGround =
  "rounded-lg border border-solid border-glass-edge bg-glass px-4 py-1 " +
  "shadow-[var(--shadow-1),inset_0_1px_0_var(--glass-edge)] " +
  "backdrop-blur-glass backdrop-saturate-[var(--glass-saturate)] " +
  "supports-[not(backdrop-filter:blur(1px))]:backdrop-filter-none " +
  "supports-[not(backdrop-filter:blur(1px))]:bg-glass-flat " +
  "[@media(prefers-reduced-transparency:reduce)]:backdrop-filter-none " +
  "[@media(prefers-reduced-transparency:reduce)]:bg-glass-solid";

const chipBase =
  "inline-flex h-[calc(var(--control-h-sm)+var(--s-1))] cursor-pointer select-none items-center gap-2 whitespace-nowrap " +
  "rounded-full border-0 bg-glass-solid pr-3 pl-1 text-text type-label [font-weight:600]! normal-case " +
  "transition-[scale,background-color] duration-fast ease-[var(--spring),var(--ease)] " +
  "hover:bg-[color-mix(in_srgb,var(--glass-solid)_92%,var(--text))] " +
  "active:scale-[0.96] active:bg-[color-mix(in_srgb,var(--glass-solid)_85%,var(--text))] " +
  "aria-expanded:bg-[color-mix(in_srgb,var(--glass-solid)_85%,var(--text))] " +
  "motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1] " +
  "outline-solid outline-focus outline-offset-focus focus-visible:outline-accent " +
  "[&>svg]:size-icon-sm! [&>svg]:text-text-2";

// The Guest chip is a label: the same shape, but not pressable.
const guestChip =
  "inline-flex h-[calc(var(--control-h-sm)+var(--s-1))] select-none items-center gap-2 whitespace-nowrap " +
  "rounded-full border-0 bg-glass-solid pr-3 pl-1 text-text type-label [font-weight:600]! normal-case " +
  "[&>svg]:size-icon-sm! [&>svg]:text-text-2";

// The ring colour is chosen here, not in chipBase, so one class sets it.
const restRing = "outline-transparent";
const touchedRing = "outline-accent";

// A guest has no accent of their own: a neutral ring.
const guestAccent =
  "[--accent:var(--text-2)] [--accent-text:var(--text-2)] [--accent-soft:var(--control)]";

function Ring({ person, guest }: { person?: CallPerson; guest?: boolean }) {
  const photo = guest ? undefined : person?.photo;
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
      aria-hidden="true"
      className={join(
        "box-border grid size-[calc(var(--control-h-sm)-var(--s-1))] flex-none place-items-center rounded-full",
        "border-[length:calc(var(--s-1)/2)] border-solid border-accent bg-accent-soft text-text",
        "type-caption [font-weight:600]! tracking-[0]! normal-case",
        "[&>svg]:size-icon-sm! [&>svg]:text-text-2",
        photo && "text-[0px]!",
      )}
      style={ground}
    >
      {guest ? <UserCircle /> : photo ? null : person?.initial}
    </span>
  );
}

export type CallPersonChipProps = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "children"
> & {
  /** The recognised person. Without it and without `guest` nothing shows. */
  person?: CallPerson;
  /** A voice that is not recognised: a neutral ring, the user icon and the word Guest. */
  guest?: boolean;
  /** The chip was touched: a ring around it. */
  touched?: boolean;
  /** The menu is open at first. */
  menuOpen?: boolean;
  /** Where the menu sits under the chip: centred on it (the narrow form), or at its left edge (the wide form). */
  menuAt?: "centre" | "start";
  /** "This is not <name>": reports the match as wrong. */
  onNotPerson?: () => void;
};

/**
 * The person the assistant talks to: their ring, their name and a caret. A
 * touch opens a menu with one item that reports a wrong match. A guest
 * names no person: its chip is a plain label without a caret, and a touch
 * opens nothing.
 */
export function CallPersonChip({
  person,
  guest,
  touched,
  menuOpen,
  menuAt = "centre",
  onNotPerson,
  className,
  ...rest
}: CallPersonChipProps) {
  if (guest) {
    // The Guest chip names no person: a plain label with no caret, and a
    // touch opens nothing.
    return (
      <span className={join(guestChip, guestAccent, className)}>
        <Ring guest />
        Guest
      </span>
    );
  }
  if (!person) return null;
  return (
    <MenuButton
      label={`${person.name}, the match of the voice`}
      defaultOpen={menuOpen}
      // The menu is the sibling after the chip: centred on it, as on the page.
      className={
        menuAt === "centre"
          ? "[&>*:not(button)]:left-1/2! [&>*:not(button)]:min-w-[220px] [&>*:not(button)]:-translate-x-1/2"
          : "[&>*:not(button)]:min-w-[220px]"
      }
      trigger={(trigger) => (
        <button
          type="button"
          className={join(
            chipBase,
            touched ? touchedRing : restRing,
            className,
          )}
          {...rest}
          {...trigger}
        >
          <Ring person={person} />
          {person.name}
          <CaretDown />
        </button>
      )}
    >
      <MenuItem onSelect={onNotPerson}>This is not {person.name}</MenuItem>
    </MenuButton>
  );
}

export type CallHeaderProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children"
> & {
  /** The assistant's name. */
  name: string;
  state: CallState;
  /** The length of the call. Only Listening shows it. */
  time?: string;
  /** The recognised person. Without it and without `guest` there is no chip. */
  person?: CallPerson;
  /** A voice that is not recognised carries on as a guest. */
  guest?: boolean;
  /** The chip was touched: a ring around it. */
  touched?: boolean;
  /** The menu of the chip is open at first. */
  menuOpen?: boolean;
  /** "This is not <name>": reports the match as wrong. */
  onNotPerson?: () => void;
  /** Wide: at the top left of the stage, the chip beside the name. Narrow is centred, the chip under the state line. */
  wide?: boolean;
  /** Read across a room (the tablet): the name in title size, the state in body size. */
  far?: boolean;
  /** Over a household wallpaper: the name and state sit on a small glass ground. */
  onPhoto?: boolean;
  /** Where blur is not possible: the ground over a photo is flat glass. */
  fallback?: "no-blur";
  /** A class for the chip alone, such as the person's accent, when the dot keeps the device's accent. */
  chipClassName?: string;
};

/** The top of a call and of the stage: the name, a state line and the chip of the person it talks to. */
export function CallHeader({
  name,
  state,
  time,
  person,
  guest,
  touched,
  menuOpen,
  onNotPerson,
  wide,
  far,
  onPhoto,
  fallback,
  chipClassName,
  className,
  ...rest
}: CallHeaderProps) {
  return (
    <div
      className={join(
        "flex min-w-[0]",
        wide
          ? "flex-row items-center gap-4 text-left"
          : "flex-col items-center gap-2 text-center",
        person?.accent,
        className,
      )}
      {...rest}
    >
      <div
        className={join(
          "flex min-w-[0] flex-col gap-[2px]",
          wide ? "items-start" : "items-center",
          onPhoto && photoGround,
          onPhoto &&
            fallback === "no-blur" &&
            "backdrop-filter-none bg-glass-flat",
        )}
      >
        <span
          className={join(
            "max-w-full overflow-hidden text-ellipsis whitespace-nowrap text-text",
            far ? "type-title" : "type-heading",
          )}
        >
          {name}
        </span>
        <CallStateLine
          state={state}
          time={time}
          className={join(far && "type-body!", onPhoto && "text-text!")}
        />
      </div>
      <CallPersonChip
        person={person}
        guest={guest}
        touched={touched}
        menuOpen={menuOpen}
        menuAt={wide ? "start" : "centre"}
        className={chipClassName}
        onNotPerson={onNotPerson}
      />
    </div>
  );
}
