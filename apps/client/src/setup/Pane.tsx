import type { Icon as PhosphorIcon } from "@heem/assets/icons";
import { Backdrop, BackLink, Button, Glass, Icon, Link } from "@heem/ui";
import type { ReactNode } from "react";

// The dots of the steps: done is filled, the step now is longer, the rest an
// open ring. There is no Steps component in @heem/ui yet, so they are drawn
// here with the tokens.
function StepDots(props: { count: number; current: number }) {
  return (
    <div
      className="flex items-center justify-center gap-2"
      role="img"
      aria-label={`Step ${props.current + 1} of ${props.count}`}
    >
      {Array.from({ length: props.count }, (_, index) => {
        const look =
          index < props.current
            ? "size-2 bg-accent"
            : index === props.current
              ? "h-2 w-5 bg-accent"
              : "size-2 border border-solid border-text-3";
        return (
          <span
            key={index}
            className={`rounded-full transition-all duration-base ease-standard ${look}`}
          />
        );
      })}
    </div>
  );
}

/**
 * One step of the set-up: the dots and a back link on top, then one thick
 * glass pane 384 wide with a round symbol, a title, a sentence, the body, a
 * quiet link and Continue as the one primary button.
 */
export function SetupPane(props: {
  step: number;
  steps: number;
  symbol: PhosphorIcon;
  title: string;
  lead: string;
  children: ReactNode;
  onBack?: () => void;
  continueLabel?: string;
  continueOff?: boolean;
  waiting?: boolean;
  /** Left out: the pane has no Continue button. */
  onContinue?: () => void;
  quietLink?: { label: string; onClick: () => void };
  /** A button under Continue, for another way to do the same. */
  otherWay?: { label: string; onClick: () => void; waiting?: boolean };
}) {
  return (
    <Backdrop className="flex min-h-screen flex-col">
      <div className="grid min-h-control-sm grid-cols-[1fr_auto_1fr] items-center pt-[calc(0.75rem+var(--safe-top))] pr-[calc(0.5rem+var(--safe-right))] pl-[calc(0.5rem+var(--safe-left))]">
        <div className="justify-self-start">
          {props.onBack ? (
            <BackLink onClick={props.onBack}>Back</BackLink>
          ) : null}
        </div>
        <StepDots count={props.steps} current={props.step} />
        <span />
      </div>
      <div className="flex flex-1 items-center justify-center p-6 pr-[calc(1.5rem+var(--safe-right))] pb-[calc(1.5rem+var(--safe-bottom))] pl-[calc(1.5rem+var(--safe-left))]">
        <Glass
          thick
          className="flex w-[384px] in-[.compact]:w-[320px] max-w-full flex-col gap-4 p-6"
        >
          <span className="flex size-12 items-center justify-center self-center rounded-full bg-accent-soft text-accent-text">
            <Icon icon={props.symbol} />
          </span>
          <h1 className="type-title text-center">{props.title}</h1>
          <p className="type-body -mt-2 text-center text-text-2">
            {props.lead}
          </p>
          {props.children}
          {props.quietLink ? (
            <Link className="self-center" onClick={props.quietLink.onClick}>
              {props.quietLink.label}
            </Link>
          ) : null}
          {props.onContinue ? (
            <Button
              kind="primary"
              size="large"
              block
              waiting={props.waiting}
              disabled={props.continueOff}
              onClick={props.onContinue}
            >
              {props.continueLabel ?? "Continue"}
            </Button>
          ) : null}
          {props.otherWay ? (
            <Button
              size="large"
              block
              className="-mt-1"
              waiting={props.otherWay.waiting}
              disabled={props.waiting}
              onClick={props.otherWay.onClick}
            >
              {props.otherWay.label}
            </Button>
          ) : null}
        </Glass>
      </div>
    </Backdrop>
  );
}
