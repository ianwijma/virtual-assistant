// The inputs and the button of a composed card, drawn with the core
// components. What a person enters goes into the card's data as it was typed.

import { type ReactNode, useContext, useId, useState } from "react";
import { Button } from "../../core/button/Button";
import { Checkbox } from "../../core/checkbox/Checkbox";
import { ChoiceChip } from "../../core/chip/Chip";
import { Field } from "../../core/field/Field";
import { Label } from "../../core/label/Label";
import { Choice, RadioGroup } from "../../core/radio/Radio";
import { Segmented } from "../../core/segmented/Segmented";
import { Select } from "../../core/select/Select";
import { cx } from "../../core/shared/hooks";
import { Slider } from "../../core/slider/Slider";
import { normaliseValue } from "../../core/slider/slider";
import { Toggle } from "../../core/toggle/Toggle";
import { ModalTriggerContext } from "./BaseContents";
import {
  InputMessage,
  type InputValues,
  plainText,
  useCardAround,
  useCardInput,
  type ViewProps,
  writtenProperty,
} from "./drawing";
import { InsideButtonContext, iconWords } from "./textAndIcons";

type ChoiceOption = { label?: unknown; value: string };

function readOptions(options: unknown): { label: string; value: string }[] {
  return (Array.isArray(options) ? (options as ChoiceOption[]) : []).map(
    (option) => ({ value: option.value, label: plainText(option.label) }),
  );
}

/** The label over a group of choices, which names the group. */
export function GroupLabel({ id, children }: { id: string; children: string }) {
  return children ? (
    <Label kind="field" id={id}>
      {children}
    </Label>
  ) : null;
}

// ----------------------------------------------------------------- typed text

type TextFieldValues = InputValues<string> & {
  placeholder?: unknown;
  variant?: "longText" | "number" | "shortText" | "obscured";
};

export function TextFieldView(view: ViewProps<TextFieldValues>) {
  const { props } = view;
  const long = props.variant === "longText";
  const text = plainText(props.value);
  // A field of one line shows no line breaks.
  const shown = long ? text : text.replace(/[\r\n]/g, "");
  const input = useCardInput(view, "input, textarea", shown);
  return (
    <div {...input.frame}>
      <Field
        label={plainText(props.label)}
        placeholder={plainText(props.placeholder) || undefined}
        value={shown}
        onValueChange={input.setValue}
        multiline={long}
        type={props.variant === "obscured" ? "password" : "text"}
        // Not a number input: that one drops what it cannot read as a number.
        inputMode={props.variant === "number" ? "decimal" : undefined}
        // The browser must not keep what is entered on a card.
        autoComplete="off"
        disabled={input.disabled}
        message={input.message}
      />
    </div>
  );
}

// --------------------------------------------------------------- date and time

/** A day a date field can show, such as 2027-01-16. Else nothing. */
function realDay(text: string): string {
  const day = text.slice(0, 10);
  const moment = new Date(`${day}T00:00:00Z`);
  return /^\d{4}-\d{2}-\d{2}$/.test(day) &&
    !Number.isNaN(moment.getTime()) &&
    moment.toISOString().startsWith(day)
    ? day
    : "";
}

/** A time a time field can show, such as 09:30. Else nothing. */
function realTime(text: string): string {
  const time = text.slice(0, 5);
  return /^([01]\d|2[0-3]):[0-5]\d$/.test(time) ? time : "";
}

/** The day and the time of an ISO value. Either may be missing. */
function readMoment(value: unknown): { day: string; time: string } {
  const [first = "", second = ""] = plainText(value).split("T");
  return { day: realDay(first), time: realTime(second || first) };
}

/** Only what was chosen: a missing day or time is never made up. */
function writeMoment(day: string, time: string): string {
  return day && time ? `${day}T${time}:00` : day || time;
}

type DateTimeValues = InputValues<string> & {
  enableDate?: boolean;
  enableTime?: boolean;
  min?: unknown;
  max?: unknown;
};

export function DateTimeInputView(view: ViewProps<DateTimeValues>) {
  const { props } = view;
  const id = useId();
  const label = plainText(props.label);
  const withTime = props.enableTime === true;
  const withDay = props.enableDate === true || !withTime;
  const both = withDay && withTime;
  const read = readMoment(props.value);
  const day = withDay ? read.day : "";
  const time = withTime ? read.time : "";
  const input = useCardInput(
    view,
    "[role=group], input",
    writeMoment(day, time),
  );
  const min = readMoment(props.min);
  const max = readMoment(props.max);
  const shared = {
    autoComplete: "off",
    disabled: input.disabled,
    error: Boolean(input.message),
    "aria-describedby": input.message ? `${id}-message` : undefined,
  };
  const dayField = (
    <Field
      {...shared}
      label={both ? undefined : label || "Day"}
      aria-label={both ? "Day" : undefined}
      type="date"
      min={min.day || undefined}
      max={max.day || undefined}
      value={day}
      onValueChange={(next) => input.setValue(writeMoment(next, time))}
    />
  );
  const timeField = (
    <Field
      {...shared}
      label={both ? undefined : label || "Time"}
      aria-label={both ? "Time" : undefined}
      type="time"
      // The ends of a moment hold for the day; only a time alone has its own.
      min={both ? undefined : min.time || undefined}
      max={both ? undefined : max.time || undefined}
      value={time}
      onValueChange={(next) => input.setValue(writeMoment(day, next))}
    />
  );
  return (
    <div {...input.frame}>
      {both ? (
        <>
          <GroupLabel id={id}>{label}</GroupLabel>
          {/* biome-ignore lint/a11y/useSemanticElements: a fieldset cannot be a grid in every webview */}
          <div
            role="group"
            aria-labelledby={label ? id : undefined}
            aria-label={label ? undefined : "Day and time"}
            className="grid grid-cols-2 gap-2"
          >
            {dayField}
            {timeField}
          </div>
        </>
      ) : withDay ? (
        dayField
      ) : (
        timeField
      )}
      <InputMessage id={`${id}-message`} message={input.message} />
    </div>
  );
}

// ------------------------------------------------------------- on and off

/** A box to tick. Its words are not struck through: it is not an item done. */
function TickRow({
  checked,
  disabled,
  onChange,
  children,
  describedBy,
}: {
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
  children: string;
  describedBy?: string;
}) {
  const id = useId();
  return (
    <div className="flex min-w-[0] items-center">
      <Checkbox
        id={id}
        checked={checked}
        disabled={disabled}
        aria-describedby={describedBy}
        onChange={(event) => onChange(event.target.checked)}
      />
      <label
        htmlFor={id}
        className={cx(
          "type-body min-w-[0] flex-1 py-2 [overflow-wrap:anywhere]",
          disabled ? "text-text-3" : "cursor-pointer text-text",
        )}
      >
        {children}
      </label>
    </div>
  );
}

export function CheckBoxView(view: ViewProps<InputValues<boolean>>) {
  const { props } = view;
  const checked = props.value === true;
  const input = useCardInput(view, "input", checked);
  const id = useId();
  return (
    <div {...input.frame}>
      <TickRow
        checked={checked}
        disabled={input.disabled}
        onChange={input.setValue}
        describedBy={input.message ? id : undefined}
      >
        {plainText(props.label)}
      </TickRow>
      <InputMessage id={id} message={input.message} />
    </div>
  );
}

export function ToggleView(view: ViewProps<InputValues<boolean>>) {
  const { props } = view;
  const checked = props.value === true;
  const input = useCardInput(view, "button", checked);
  const id = useId();
  return (
    <div {...input.frame}>
      <div className="flex min-h-control min-w-[0] items-center gap-3">
        <label
          htmlFor={id}
          className={cx(
            "type-body min-w-[0] flex-1 [overflow-wrap:anywhere]",
            input.disabled ? "text-text-3" : "cursor-pointer text-text",
          )}
        >
          {plainText(props.label)}
        </label>
        <Toggle
          id={id}
          checked={checked}
          onCheckedChange={input.setValue}
          disabled={input.disabled}
        />
      </div>
    </div>
  );
}

// -------------------------------------------------------------- one of several

type OneOfValues = InputValues<string> & { options?: unknown };

/**
 * The options and the chosen one. Nothing is chosen while the card's data has
 * no value, or one that is not among the options: no choice is made up.
 */
function readOneOf(props: OneOfValues) {
  const options = readOptions(props.options);
  const value = plainText(props.value);
  return {
    options,
    chosen: options.some((option) => option.value === value) ? value : "",
  };
}

export function SelectView(view: ViewProps<OneOfValues>) {
  const { props } = view;
  const { options, chosen } = readOneOf(props);
  const input = useCardInput(view, "button", chosen);
  return (
    <div {...input.frame}>
      <Select
        label={plainText(props.label)}
        options={options}
        value={chosen}
        onValueChange={input.setValue}
        placeholder="Choose one"
        disabled={input.disabled}
      />
    </div>
  );
}

export function SegmentedView(view: ViewProps<OneOfValues>) {
  const { props } = view;
  const { options, chosen } = readOneOf(props);
  const input = useCardInput(view, "[role=radiogroup]", chosen);
  const id = useId();
  return (
    <div {...input.frame}>
      <GroupLabel id={id}>{plainText(props.label)}</GroupLabel>
      <Segmented
        block
        aria-labelledby={id}
        options={options}
        value={chosen}
        onValueChange={input.setValue}
        disabled={input.disabled}
      />
    </div>
  );
}

function RadioRows({
  labelId,
  options,
  value,
  onChange,
  disabled,
}: {
  labelId: string;
  options: { label: string; value: string }[];
  value: string;
  onChange: (value: string) => void;
  disabled: boolean;
}) {
  return (
    <RadioGroup
      aria-labelledby={labelId}
      value={value}
      onValueChange={onChange}
      disabled={disabled}
    >
      {options.map((option) => (
        <Choice key={option.value} value={option.value} title={option.label} />
      ))}
    </RadioGroup>
  );
}

export function RadioChoicesView(view: ViewProps<OneOfValues>) {
  const { props } = view;
  const { options, chosen } = readOneOf(props);
  const input = useCardInput(view, "[role=radiogroup]", chosen);
  const id = useId();
  return (
    <div {...input.frame}>
      <GroupLabel id={id}>{plainText(props.label)}</GroupLabel>
      <RadioRows
        labelId={id}
        options={options}
        value={chosen}
        onChange={input.setValue}
        disabled={input.disabled}
      />
    </div>
  );
}

type ChoicePickerValues = InputValues<string[]> & {
  options?: unknown;
  variant?: "multipleSelection" | "mutuallyExclusive";
  displayStyle?: "checkbox" | "chips";
  filterable?: boolean;
};

/** One or several of a list, as rows or as chips. */
export function ChoicePickerView(view: ViewProps<ChoicePickerValues>) {
  const { props } = view;
  const id = useId();
  const [filter, setFilter] = useState("");
  const several = props.variant === "multipleSelection";
  const options = readOptions(props.options);
  // Only what is among the options, and one at most where only one may be.
  const chosen = (Array.isArray(props.value) ? props.value : [])
    .filter((value) => options.some((option) => option.value === value))
    .slice(0, several ? undefined : 1);
  const input = useCardInput(view, "[role=radiogroup], [role=group]", chosen);
  const label = plainText(props.label);
  const shown = options.filter((option) =>
    option.label.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  const change = (value: string, on: boolean) => {
    if (!several) input.setValue(on ? [value] : []);
    else if (on) input.setValue([...chosen, value]);
    else input.setValue(chosen.filter((entry) => entry !== value));
  };
  const group = (className: string, rows: ReactNode) => (
    // biome-ignore lint/a11y/useSemanticElements: the label stands outside, as over every other input
    <div
      role="group"
      aria-labelledby={label ? id : undefined}
      className={className}
    >
      {rows}
    </div>
  );
  return (
    <div {...input.frame}>
      <GroupLabel id={id}>{label}</GroupLabel>
      {props.filterable ? (
        <Field
          size="small"
          aria-label="Filter the choices"
          placeholder="Filter"
          autoComplete="off"
          value={filter}
          onValueChange={setFilter}
          disabled={input.disabled}
        />
      ) : null}
      {props.displayStyle === "chips" ? (
        group(
          "flex flex-wrap gap-2",
          shown.map((option) => (
            <ChoiceChip
              key={option.value}
              chosen={chosen.includes(option.value)}
              disabled={input.disabled}
              onClick={() =>
                change(option.value, !several || !chosen.includes(option.value))
              }
            >
              {option.label}
            </ChoiceChip>
          )),
        )
      ) : several ? (
        group(
          "flex flex-col",
          shown.map((option) => (
            <TickRow
              key={option.value}
              checked={chosen.includes(option.value)}
              disabled={input.disabled}
              onChange={(on) => change(option.value, on)}
            >
              {option.label}
            </TickRow>
          )),
        )
      ) : (
        <RadioRows
          labelId={id}
          options={shown}
          value={chosen[0] ?? ""}
          onChange={(value) => change(value, true)}
          disabled={input.disabled}
        />
      )}
      <InputMessage id={`${id}-message`} message={input.message} />
    </div>
  );
}

// ------------------------------------------------------------------- a number

type SliderValues = InputValues<number> & {
  min?: number;
  max?: number;
  steps?: number;
};

export function SliderView(view: ViewProps<SliderValues>) {
  const { props } = view;
  const id = useId();
  const min = props.min ?? 0;
  const max = props.max ?? 100;
  const range = max - min;
  // `steps` is a number of parts. Without it: whole numbers, or a hundred
  // parts when the range is too short for them.
  const step = props.steps ? range / props.steps : range > 1 ? 1 : range / 100;
  // One number for the bar, the words and the card's data: on a step, and no
  // longer than it reads well, so a third is 3.33.
  const onStep = (value: number) => {
    const digits = step > 0 ? Math.ceil(-Math.log10(step)) + 2 : 2;
    return Number(
      normaliseValue(value, min, max, step).toFixed(
        Math.min(12, Math.max(2, digits)),
      ),
    );
  };
  const shown = onStep(typeof props.value === "number" ? props.value : min);
  const input = useCardInput(view, "input", shown);
  return (
    <div {...input.frame}>
      <Label kind="field" htmlFor={id}>
        {plainText(props.label)}
      </Label>
      <Slider
        id={id}
        min={min}
        max={max}
        step={step}
        value={shown}
        onValueChange={(value) => input.setValue(onStep(value))}
        format={() => String(shown)}
        disabled={input.disabled}
      />
      <InputMessage id={`${id}-message`} message={input.message} />
    </div>
  );
}

// ------------------------------------------------------------------ the button

const kinds = {
  default: "default",
  primary: "primary",
  borderless: "quiet",
} as const;

type ButtonValues = {
  child?: string;
  variant?: keyof typeof kinds;
  action?: () => Promise<void>;
  isValid?: boolean;
  validationErrors?: string[];
  "@accessibility"?: { label?: unknown };
};

/**
 * A button that sends an answer (`event`) or does something on the device
 * (`functionCall`). Only the first switches the card off. The button that
 * opens a modal does only that.
 */
export function ButtonView({
  props,
  context,
  buildChild,
  accessibilityRef,
}: ViewProps<ButtonValues>) {
  const { locked, waitingButton, onAnswerPressed } = useCardAround();
  const trigger = useContext(ModalTriggerContext);
  const messageId = useId();
  // A button in a list's template is drawn once for each row.
  const button = `${context.dataContext.path} ${context.componentModel.id}`;
  const waiting = locked && waitingButton === button;
  const written = writtenProperty(context, "action");
  const answers =
    typeof written === "object" && written !== null && "event" in written;
  const child = context.surfaceComponents.get(
    String(writtenProperty(context, "child")),
  );
  const iconOnly = child?.type === "Icon";
  const refused = props.isValid === false && !trigger;
  const message = refused ? props.validationErrors?.join(" ") : undefined;
  const press = () => {
    if (trigger) {
      trigger();
      return;
    }
    if (answers) onAnswerPressed(button);
    void props.action?.();
  };
  const drawnButton = (
    <Button
      ref={props["@accessibility"] ? accessibilityRef : undefined}
      kind={kinds[props.variant ?? "default"]}
      iconOnly={iconOnly}
      aria-label={
        iconOnly ? iconWords(child.properties.name) || "Button" : undefined
      }
      aria-haspopup={trigger ? "dialog" : undefined}
      aria-describedby={message ? messageId : undefined}
      waiting={waiting}
      disabled={(locked && !waiting) || refused}
      onClick={press}
      // Long words wrap inside the button instead of leaving the card. Its
      // height is its own, also in a row that stretches what it holds.
      className={
        iconOnly
          ? undefined
          : "h-fit! min-h-control max-w-full py-1 whitespace-normal!"
      }
    >
      <InsideButtonContext.Provider value={true}>
        {props.child ? buildChild(props.child) : null}
      </InsideButtonContext.Provider>
    </Button>
  );
  if (!message) return drawnButton;
  return (
    <div className="flex min-w-[0] flex-col gap-1">
      {drawnButton}
      <span id={messageId} className="type-label text-text-2">
        {message}
      </span>
    </div>
  );
}

/** A small caption over a group or a control. */
export function LabelView({ props }: ViewProps<{ text?: unknown }>) {
  return (
    <Label className="px-[0]! [overflow-wrap:anywhere]">
      {plainText(props.text)}
    </Label>
  );
}
