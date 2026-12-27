import { CaretDown, CaretRight } from "@heem/assets/icons";
import {
  Dot,
  Field,
  FieldMessage,
  Icon,
  Segmented,
  SettingsField,
  SettingsGrid,
  SettingsLine,
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import {
  INTERRUPTION_FIELDS,
  type InterruptionTexts,
  interruptionProblem,
  secondsWords,
  TURN_END_CHOICES,
} from "./turnTaking";

/** The silence that ends a person's turn, in the open: the one people look for. */
export function TurnEndChoice(props: {
  value: number;
  changed: boolean;
  /** Why the server did not save it. */
  message?: string;
  onValueChange: (ms: number) => void;
}) {
  const label = "How long Heem waits when you pause";
  const [short, normal, long] = TURN_END_CHOICES;
  // A wait that no choice stands for is said, and no choice shows as chosen.
  const isOther = TURN_END_CHOICES.every((one) => one.ms !== props.value);
  return (
    <SettingsLine>
      <SettingsField label={label} changed={props.changed}>
        <Segmented
          aria-label={label}
          options={TURN_END_CHOICES.map((one) => ({
            value: String(one.ms),
            label: one.label,
          }))}
          value={String(props.value)}
          onValueChange={(ms) => props.onValueChange(Number(ms))}
        />
      </SettingsField>
      <span className="type-label text-text-2">
        {isOther ? `Now ${secondsWords(props.value)}. ` : null}
        {short.label} is {secondsWords(short.ms)}, {normal.label}{" "}
        {normal.ms / 1000} and {long.label} {long.ms / 1000}. Every answer comes
        that much later.
      </span>
      {props.message ? <FieldMessage>{props.message}</FieldMessage> : null}
    </SettingsLine>
  );
}

/** A part of a settings group that is folded at first. */
export function FoldedSettings(props: {
  title: string;
  description: string;
  /** Something inside differs from what is saved: the dot shows when folded too. */
  changed: boolean;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  children: ReactNode;
}) {
  return (
    <div className="flex min-w-[0] flex-col">
      <button
        type="button"
        aria-expanded={props.open}
        onClick={() => props.onOpenChange(!props.open)}
        className="flex min-h-row cursor-pointer items-center gap-3 border-0 bg-transparent px-pad py-2 text-left text-text"
      >
        <span className="flex min-w-[0] flex-1 flex-col">
          <span className="type-body flex items-center gap-2">
            {props.title}
            {props.changed ? <Dot kind="accent" label="Changed" /> : null}
          </span>
          <span className="type-label text-text-2">{props.description}</span>
        </span>
        <Icon icon={props.open ? CaretDown : CaretRight} small />
      </button>
      {props.open ? props.children : null}
    </div>
  );
}

/** The three interruption numbers, each in seconds. */
export function InterruptionNumbers(props: {
  texts: InterruptionTexts;
  saved: InterruptionTexts;
  /** After a save was tried: what is wrong shows without leaving the field. */
  showProblems: boolean;
  /** Why the server did not save them. */
  message?: string;
  onChange: (texts: InterruptionTexts) => void;
}) {
  const [left, setLeft] = useState<ReadonlySet<string>>(new Set());
  return (
    <>
      <SettingsGrid>
        {INTERRUPTION_FIELDS.map((field) => {
          const text = props.texts[field.name];
          return (
            <Field
              key={field.name}
              label={field.label}
              hint={field.hint}
              type="number"
              inputMode="decimal"
              unit="seconds"
              min={field.min / 1000}
              max={field.max / 1000}
              step={0.1}
              changed={text !== props.saved[field.name]}
              message={
                props.showProblems || left.has(field.name)
                  ? interruptionProblem(field, text)
                  : undefined
              }
              value={text}
              onValueChange={(next) =>
                props.onChange({ ...props.texts, [field.name]: next })
              }
              onBlur={() => setLeft((now) => new Set(now).add(field.name))}
            />
          );
        })}
      </SettingsGrid>
      {props.message ? (
        <SettingsLine>
          <FieldMessage>{props.message}</FieldMessage>
        </SettingsLine>
      ) : null}
    </>
  );
}
