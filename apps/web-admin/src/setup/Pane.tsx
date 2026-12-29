import type { Icon as PhosphorIcon } from "@heem/assets/icons";
import { Backdrop, BackLink, Button, Glass, Icon, Link, Steps } from "@heem/ui";
import type { ReactNode } from "react";

/**
 * One step of the set-up (`steps` 0: no dots, for the sign-in form): the dots and a back link on top, then one thick
 * glass pane 320 wide (the compact width of the 384 pane) with a round symbol (or `top`), a title, a sentence,
 * the body, a quiet link and Continue as the one primary button.
 */
export function SetupPane(props: {
  step: number;
  steps: number;
  symbol: PhosphorIcon;
  /** Replaces the round symbol. */
  top?: ReactNode;
  title: string;
  lead: string;
  children: ReactNode;
  onBack?: () => void;
  continueLabel?: string;
  continueOff?: boolean;
  /** The id of what a screen reader adds to Continue, such as a warning. */
  continueDescribedBy?: string;
  waiting?: boolean;
  /** Back stays in its place but cannot be used, for a step that is under way. */
  backOff?: boolean;
  onContinue: () => void;
  quietLink?: { label: string; onClick: () => void };
  /** A second button beside Continue, for a step that can also be skipped. */
  secondary?: { label: string; onClick: () => void; disabled?: boolean };
  /** A button under Continue, for another way to do the same. */
  otherWay?: { label: string; onClick: () => void; waiting?: boolean };
}) {
  const primary = (
    <Button
      kind="primary"
      size="large"
      block
      waiting={props.waiting}
      disabled={props.continueOff}
      aria-describedby={props.continueDescribedBy}
      onClick={props.onContinue}
    >
      {props.continueLabel ?? "Continue"}
    </Button>
  );
  return (
    <Backdrop className="flex min-h-[var(--screen-h)] flex-col pt-[var(--safe-top)] pr-[var(--safe-right)] pb-[var(--safe-bottom)] pl-[var(--safe-left)]">
      <div className="grid min-h-control-sm grid-cols-[1fr_auto_1fr] items-center px-2 pt-3">
        <div className="justify-self-start">
          {props.onBack ? (
            <BackLink
              className="disabled:pointer-events-none disabled:text-text-3"
              disabled={props.waiting || props.backOff}
              onClick={props.onBack}
            >
              Back
            </BackLink>
          ) : null}
        </div>
        {props.steps > 0 ? (
          <Steps count={props.steps} current={props.step} />
        ) : (
          <span />
        )}
        <span />
      </div>
      <div className="flex flex-1 items-center justify-center p-6">
        {/* The tokens reset Tailwind's spacing scale, so the width is given in px. */}
        <Glass thick className="flex w-[320px] max-w-full flex-col gap-4 p-6">
          {props.top ?? (
            <span className="flex size-12 items-center justify-center self-center rounded-full bg-accent-soft text-accent-text">
              <Icon icon={props.symbol} />
            </span>
          )}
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
          {props.secondary ? (
            <div className="flex gap-3">
              {primary}
              <Button
                size="large"
                block
                className="px-3"
                disabled={props.secondary.disabled}
                onClick={props.secondary.onClick}
              >
                {props.secondary.label}
              </Button>
            </div>
          ) : (
            primary
          )}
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
