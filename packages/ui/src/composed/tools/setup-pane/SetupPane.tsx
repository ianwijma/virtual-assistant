import type { CSSProperties, ReactNode } from "react";
import { Button } from "../../../core/button/Button";
import { IconSymbol } from "../../../core/icon/Icon";
import { BackLink } from "../../../core/link/Link";
import { Steps } from "../../../core/progress/Progress";
import { Choice, RadioGroup } from "../../../core/radio/Radio";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";

/** One greeting of the faint words around the welcome, and where it sits. */
export type Greeting = {
  /** The greeting: "Hallo", "Bonjour". */
  word: string;
  /** The type size in pixels. */
  size: number;
  /** Where it sits, as CSS offsets from the screen's edges: "7%". */
  place: Pick<CSSProperties, "top" | "right" | "bottom" | "left">;
};

export type SetupPaneProps = {
  /** How many steps there are, the welcome among them. */
  stepCount: number;
  /** The step now, counted from 0. */
  step: number;
  /** Goes back one step. Left out on the first step; its room stays. */
  onBack?: () => void;
  /** The round symbol's icon. The welcome has `figure` instead. */
  symbol?: ReactNode;
  /** The welcome: the assistant's whole figure, drawn by the figure view. */
  figure?: ReactNode;
  /** The welcome: the large greeting. */
  hello?: string;
  /** The title of a step. */
  title?: string;
  /** One sentence under the title. */
  lead: string;
  /** The step's body: fields, choices or the code boxes. */
  children?: ReactNode;
  /** The welcome: the language chip. */
  language?: ReactNode;
  /** A quiet link: "Why is this needed?", "I have no code". */
  alternative?: ReactNode;
  /** The words of the one primary button. */
  continueLabel?: string;
  /** Continue is off until the step can go on. */
  continueOff?: boolean;
  /** Continue was pressed and the answer is awaited. */
  continueWaiting?: boolean;
  onContinue?: () => void;
  /** The greeting in a few languages around the pane; hidden on a narrow screen. */
  greetings?: Greeting[];
  /** Where glass cannot be blurred. */
  fallback?: "no-blur" | "solid";
  className?: string;
};

/**
 * One step of the first-run set-up: the dots on top, a back link, a round
 * symbol, a title and a sentence, the fields or choices, and Continue inside
 * a thick glass pane. The same for every device. Put it on the backdrop.
 */
export function SetupPane({
  stepCount,
  step,
  onBack,
  symbol,
  figure,
  hello,
  title,
  lead,
  children,
  language,
  alternative,
  continueLabel = "Continue",
  continueOff = false,
  continueWaiting = false,
  onContinue,
  greetings,
  fallback,
  className,
}: SetupPaneProps) {
  return (
    <SetupScreen className={className}>
      {greetings ? (
        <div
          aria-hidden
          className="pointer-events-none absolute inset-[0] z-0 @max-[560px]:hidden"
        >
          {greetings.map((greeting) => (
            <span
              key={greeting.word}
              className="absolute whitespace-nowrap text-text-3 tracking-[-.02em] [font-weight:600]"
              style={{ ...greeting.place, fontSize: greeting.size }}
            >
              {greeting.word}
            </span>
          ))}
        </div>
      ) : null}
      <SetupTop stepCount={stepCount} step={step} onBack={onBack} />
      <div className="flex min-h-[0] flex-1 flex-col items-center justify-center gap-3 pt-4">
        <Glass
          thick
          fallback={fallback}
          className={cx(
            "relative z-[1] box-border flex w-full max-w-[384px] flex-col items-center gap-3 text-center",
            "p-6 [.compact_&]:max-w-[320px] [.compact_&]:p-5 @max-[380px]:p-4",
          )}
        >
          {figure ? (
            <span className="mb-1 flex">{figure}</span>
          ) : symbol ? (
            <IconSymbol>{symbol}</IconSymbol>
          ) : null}
          {hello ? (
            <div className="type-display-xl leading-[1] tracking-[-.04em]! [.compact_&]:[font-size:var(--s-16)]">
              {hello}
            </div>
          ) : null}
          {title ? (
            <div className="type-display tracking-[-.02em]! [.compact_&]:type-title">
              {title}
            </div>
          ) : null}
          <div className="type-body -mt-1 text-text-2">{lead}</div>
          {language}
          {children ? (
            <div className="mt-1 flex w-full flex-col items-center gap-3 text-left">
              {children}
            </div>
          ) : null}
          {alternative}
          <Button
            kind="primary"
            size="large"
            block
            className="mt-1"
            disabled={continueOff}
            waiting={continueWaiting}
            onClick={onContinue}
          >
            {continueLabel}
          </Button>
        </Glass>
      </div>
    </SetupScreen>
  );
}

/** The screen of a step: the query container the pane's padding follows. */
export function SetupScreen({
  className,
  children,
}: {
  className?: string;
  children: ReactNode;
}) {
  return (
    // Under 380 wide the pane's padding is less.
    <div
      className={cx(
        "@container relative flex min-h-full flex-col px-3 py-4",
        className,
      )}
    >
      {children}
    </div>
  );
}

/** The top row: the back link at the start, the dots in the middle, the end empty. */
export function SetupTop({
  stepCount,
  step,
  onBack,
}: Pick<SetupPaneProps, "stepCount" | "step" | "onBack">) {
  return (
    <div className="grid min-h-[var(--control-h-sm)] flex-none grid-cols-[1fr_auto_1fr] items-center px-2">
      <span className="justify-self-start">
        {onBack ? <BackLink onClick={onBack}>Back</BackLink> : null}
      </span>
      <Steps count={stepCount} current={step} className="col-start-2" />
      <span />
    </div>
  );
}

/** Two fields to a line and the rest full width: give a field `col-span-full` to take the whole line. */
export function SetupFields({
  className,
  children,
}: {
  className?: string;
  children: ReactNode;
}) {
  return (
    <div
      className={cx(
        "grid w-full grid-cols-[1fr_calc(var(--s-16)+var(--s-6))] gap-3",
        className,
      )}
    >
      {children}
    </div>
  );
}

/** The choices of a step, as cards with a radio: one is chosen. */
export function SetupChoices({
  value,
  onValueChange,
  label,
  children,
}: {
  value: string;
  onValueChange?: (value: string) => void;
  /** What is being chosen, for a screen reader. */
  label: string;
  children: ReactNode;
}) {
  return (
    <RadioGroup
      aria-label={label}
      value={value}
      onValueChange={onValueChange}
      slide={false}
      className="gap-2"
    >
      {children}
    </RadioGroup>
  );
}

/** One choice card of a step: a radio, a title and one line. */
export function SetupChoice({
  value,
  title,
  description,
}: {
  value: string;
  title: string;
  description?: string;
}) {
  return (
    <Choice
      value={value}
      title={title}
      description={description}
      className={cx(
        "border border-line border-solid bg-control hover:bg-control-hover",
        // The chosen card: the accent outline and tint over the control ground.
        "data-[chosen]:border-accent data-[chosen]:[background:linear-gradient(var(--accent-soft),var(--accent-soft)),var(--control)]",
      )}
    />
  );
}
