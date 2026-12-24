import { Lock, UserCircle } from "@heem/assets/icons";
import {
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
  useRef,
} from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Dot } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Field } from "../../../core/field/Field";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { radioKeyTarget } from "../../../core/shared/radio-group";
import { chooseIn, type PickerChoice, questionOf } from "./person-picker";

// The fade at the cut of a long row, as the sheet's scrolling content has.
const fade =
  "linear-gradient(to bottom, #000 calc(100% - var(--control-h) * .6), transparent)";
const fadeStyle: CSSProperties = { WebkitMaskImage: fade, maskImage: fade };

// A guest has a neutral ring and no accent of their own.
const guestRing =
  "[--accent:var(--text-2)] [--accent-text:var(--text-2)] [--accent-soft:var(--control)]";

type ChoiceProps = {
  choice: PickerChoice;
  chosen: boolean;
  disabled: boolean;
  /** The one choice that takes the Tab key. */
  tabbable: boolean;
  several: boolean;
  onChoose?: (choiceId: string) => void;
};

/** One choice: a person in their ring, or a device in its box, over a name. */
function PickerChoiceButton({
  choice,
  chosen,
  disabled,
  tabbable,
  several,
  onChoose,
}: ChoiceProps) {
  const device = choice.deviceIcon !== undefined;
  const subline = choice.offline ? (
    "Offline"
  ) : choice.signedIn ? (
    <>
      <Dot kind="success" />
      Signed in
    </>
  ) : (
    (choice.note ?? null)
  );

  return (
    <button
      type="button"
      {...(several
        ? { "aria-pressed": chosen }
        : { role: "radio", "aria-checked": chosen })}
      disabled={disabled}
      tabIndex={tabbable ? 0 : -1}
      onClick={() => onChoose?.(choice.id)}
      className={cx(
        "flex w-[calc(var(--s-16)+var(--s-6))] min-w-[0] flex-none cursor-pointer select-none flex-col items-center gap-2 rounded-lg border-0 px-1 py-2 text-text",
        "type-label [font-weight:600]!",
        choice.accentClass,
        // The press gives a little on the spring; the ground fades on the
        // standard easing. CSS, so the pressed still can be shown in a story.
        "transition-[scale,background-color,outline-color] duration-fast ease-[var(--spring),var(--ease),var(--ease)]",
        "active:scale-[0.97] disabled:scale-[1] motion-reduce:active:scale-[1] in-[.reduced-motion]:active:scale-[1]",
        "outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent",
        chosen
          ? "bg-accent-soft hover:bg-[color-mix(in_srgb,var(--accent)_22%,transparent)]"
          : "bg-transparent hover:bg-control-hover",
        "disabled:pointer-events-none disabled:text-text-3",
      )}
    >
      {/* The ring swells inside the padding, so nothing around it moves. */}
      <span
        className={cx(
          "flex transition-[scale,opacity] duration-base ease-spring motion-reduce:transition-none in-[.reduced-motion]:transition-none",
          chosen &&
            !device &&
            "scale-[1.06] motion-reduce:scale-100 in-[.reduced-motion]:scale-100",
          disabled && !chosen && "opacity-50",
        )}
      >
        {device ? (
          <span
            className={cx(
              "grid size-[calc(var(--s-10)+var(--s-1))] place-items-center rounded-lg bg-control text-text-2 [&>svg]:size-icon!",
              chosen &&
                "text-accent-text shadow-[inset_0_0_0_calc(var(--s-1)*.75)_var(--accent)] [background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)]",
            )}
          >
            {choice.deviceIcon}
          </span>
        ) : (
          <Avatar
            size={44}
            photo={choice.photo}
            className={choice.guest ? guestRing : undefined}
          >
            {choice.guest ? <Icon icon={UserCircle} small /> : choice.initial}
          </Avatar>
        )}
      </span>
      <span
        className={cx(
          "max-w-full text-center",
          device
            ? "[-webkit-box-orient:vertical] [-webkit-line-clamp:2] [display:-webkit-box] overflow-hidden whitespace-normal leading-[1.25] [overflow-wrap:anywhere]"
            : "overflow-hidden text-ellipsis whitespace-nowrap",
        )}
      >
        {choice.name}
      </span>
      {subline ? (
        <span
          className={cx(
            "type-label flex max-w-full items-center gap-1 whitespace-nowrap [font-weight:400]!",
            disabled && !chosen ? "text-text-3" : "text-text-2",
          )}
        >
          {subline}
        </span>
      ) : null}
    </button>
  );
}

export type PersonChoicesProps = {
  /** The people, with a guest last where guests are allowed, or the devices. */
  choices: PickerChoice[];
  /** The ids of the chosen ones: none, one, or several. */
  chosenIds: string[];
  /** Called with the new choice, after a touch or Enter. */
  onChosenChange?: (chosenIds: string[]) => void;
  /** Several can be chosen. They look as one chosen does. */
  several?: boolean;
  /** Left aligned, for a card that is not a sheet. The row is centred by default. */
  start?: boolean;
  /** A long list: three lines high and a bit, then it scrolls inside with a fade. */
  scrolls?: boolean;
  /** Nobody else can be chosen now, as while signing in. */
  locked?: boolean;
  /** What the row is, for a screen reader. */
  label?: string;
  className?: string;
};

/**
 * The person picker as a row: large avatars in their accent rings (or device
 * boxes), wrapping three to a line in a window of 320. Arrows move between
 * the choices; Enter or Space chooses.
 */
export function PersonChoices({
  choices,
  chosenIds,
  onChosenChange,
  several = false,
  start,
  scrolls,
  locked,
  label,
  className,
}: PersonChoicesProps) {
  const group = useRef<HTMLDivElement>(null);
  const isDisabled = (choice: PickerChoice) =>
    Boolean(choice.offline) ||
    (Boolean(locked) && !chosenIds.includes(choice.id));
  const disabledAll = choices.map(isDisabled);
  const firstChosen = choices.findIndex(
    (choice, index) => chosenIds.includes(choice.id) && !disabledAll[index],
  );
  const tabStop = firstChosen >= 0 ? firstChosen : disabledAll.indexOf(false);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const buttons = Array.from(
      group.current?.querySelectorAll<HTMLButtonElement>("button") ?? [],
    );
    const from = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (from < 0) return;
    const target = radioKeyTarget(event.key, disabledAll, from);
    if (target === null) return;
    event.preventDefault();
    buttons[target]?.focus();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: its role is the group's or the radio group's
    // biome-ignore lint/a11y/useAriaPropsSupportedByRole: its role is the group's or the radio group's
    <div
      ref={group}
      role={several ? "group" : "radiogroup"}
      aria-label={label}
      onKeyDown={onKeyDown}
      style={scrolls ? fadeStyle : undefined}
      className={cx(
        "flex min-w-[0] flex-wrap gap-x-2 gap-y-1",
        start ? "justify-start" : "justify-center",
        scrolls &&
          "max-h-[calc(var(--s-16)*4.5)] overflow-y-auto overscroll-contain [&::-webkit-scrollbar]:hidden [scrollbar-width:none]",
        className,
      )}
    >
      {choices.map((choice, index) => (
        <PickerChoiceButton
          key={choice.id}
          choice={choice}
          chosen={chosenIds.includes(choice.id)}
          disabled={disabledAll[index] ?? false}
          tabbable={index === tabStop}
          several={several}
          onChoose={(choiceId) =>
            onChosenChange?.(chooseIn(chosenIds, choiceId, several))
          }
        />
      ))}
    </div>
  );
}

export type AccountSwitchProps = {
  people: PickerChoice[];
  /** The person chosen to sign in as. Their passcode is then asked. */
  chosenId?: string;
  onChoose?: (personId: string) => void;
  title?: string;
  passcode: string;
  onPasscodeChange?: (passcode: string) => void;
  /** One line that says the passcode is wrong. */
  passcodeError?: string;
  /** Signing in: the rest waits. */
  waiting?: boolean;
  /** A long list of people: the row scrolls after three lines. */
  scrolls?: boolean;
  /** No passcode is used, as on a tablet or in a call: the row alone is the choice. */
  withoutPasscode?: boolean;
  /** The passcode field takes the keys at once. Off, a story can show it still. */
  autoFocusPasscode?: boolean;
  /** Attributes for the passcode field, such as a `data-state` marker for a story. */
  passcodeAttributes?: { "data-state"?: string };
  onSignIn?: () => void;
  className?: string;
};

/**
 * The account switch: the people in a row, then the passcode of the one
 * chosen, with Show and Hide, and Sign in. Its frame (the window) is not part
 * of it.
 */
export function AccountSwitch({
  people,
  chosenId,
  onChoose,
  title = "Who is signing in?",
  passcode,
  onPasscodeChange,
  passcodeError,
  waiting,
  scrolls,
  withoutPasscode,
  autoFocusPasscode = true,
  passcodeAttributes,
  onSignIn,
  className,
}: AccountSwitchProps) {
  const chosen = people.find((person) => person.id === chosenId);
  return (
    <div className={cx("flex min-w-[0] flex-col gap-4 p-4", className)}>
      <span className="type-heading text-center">{title}</span>
      <PersonChoices
        choices={people}
        chosenIds={chosenId ? [chosenId] : []}
        onChosenChange={([personId]) => personId && onChoose?.(personId)}
        scrolls={scrolls}
        locked={waiting}
        label={title}
      />
      {withoutPasscode ? null : chosen ? (
        <form
          key={chosen.id}
          className="flex flex-col gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            if (passcode !== "" && !waiting) onSignIn?.();
          }}
        >
          <Field
            label={`Passcode for ${chosen.name}`}
            type="password"
            icon={<Icon icon={Lock} small />}
            placeholder="Passcode"
            autoComplete="current-password"
            // The passcode is asked at once, so the keys go straight to it.
            autoFocus={autoFocusPasscode && !waiting}
            {...passcodeAttributes}
            value={passcode}
            onValueChange={onPasscodeChange}
            message={passcodeError}
            disabled={waiting}
          />
          <Button
            type="submit"
            kind="primary"
            block
            disabled={passcode === ""}
            waiting={waiting}
          >
            Sign in
          </Button>
        </form>
      ) : (
        <span className="type-label text-center text-text-2">
          Choose who is signing in.
        </span>
      )}
    </div>
  );
}

export type PersonAskProps = {
  /** "Who is this for?", "Send to which device?". */
  title: string;
  /** The icon before the title. */
  icon: ReactNode;
  kind?: "person" | "device";
  choices: PickerChoice[];
  chosenIds: string[];
  onChosenChange?: (chosenIds: string[]) => void;
  /** Several can be chosen: the line says "Choose one or more." */
  several?: boolean;
  /** Left aligned, for a card that is not a sheet. */
  start?: boolean;
  /** A long list scrolls inside after three lines. */
  scrolls?: boolean;
  /** The one primary button. Without it: Done, and Send for a device. */
  actionLabel?: string;
  onAction?: () => void;
  onCancel?: () => void;
  className?: string;
};

/**
 * What a card opens when it asks for a person or a device: the title, a
 * line, the row, and Done (Send for a device), which is off until one is
 * chosen. The sheet round it, with its close button, is not part of it.
 */
export function PersonAsk({
  title,
  icon,
  kind = "person",
  choices,
  chosenIds,
  onChosenChange,
  several = false,
  start,
  scrolls,
  actionLabel,
  onAction,
  onCancel,
  className,
}: PersonAskProps) {
  return (
    <div className={cx("flex min-w-[0] flex-col gap-3", className)}>
      {/* The room at the end is kept for the sheet's close button. */}
      <div className="flex min-w-[0] items-center gap-2 pr-[calc(var(--control-h-sm)+var(--s-2))]">
        <span className="flex flex-none text-text-2">{icon}</span>
        <span className="type-body-strong">{title}</span>
      </div>
      <span className="type-label text-text-2">
        {questionOf(kind, several)}
      </span>
      <PersonChoices
        choices={choices}
        chosenIds={chosenIds}
        onChosenChange={onChosenChange}
        several={several}
        start={start}
        scrolls={scrolls}
        label={title}
      />
      <div className="flex gap-2 [&>button]:min-w-[0] [&>button]:flex-1">
        <Button
          kind="primary"
          disabled={chosenIds.length === 0}
          onClick={onAction}
        >
          {actionLabel ?? (kind === "device" ? "Send" : "Done")}
        </Button>
        <Button kind="quiet" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </div>
  );
}
