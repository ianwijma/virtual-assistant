import {
  Microphone,
  MicrophoneSlash,
  PhoneDisconnect,
} from "@heem/assets/icons";
import { RoundButton } from "../../../core/round-button/RoundButton";
import { cx as join } from "../../../core/shared/hooks";
import { CallStateLine } from "../call-header/CallHeader";
import type { FoldedCallProps } from "./FoldedCall";

export type FoldedCallCardProps = Pick<
  FoldedCallProps,
  "face" | "name" | "state" | "onUnfold" | "onMute" | "onEnd"
> & {
  /** In the rail of icons: the face, Mute and End under each other, with no words. */
  rail?: boolean;
};

const unfoldRing =
  "outline-solid outline-transparent outline-focus outline-offset-focus";

/**
 * The folded call in the side bar, above the person: the face, the name and
 * the state, and under them Mute and End. A touch anywhere else on the card
 * unfolds the call.
 */
export function FoldedCallCard({
  face,
  name,
  state,
  onUnfold,
  onMute,
  onEnd,
  rail,
}: FoldedCallCardProps) {
  const muted = state === "muted";
  const unfoldLabel = `${name}, unfold the call`;
  const buttons = (
    <>
      <RoundButton
        size="small"
        icon={muted ? <MicrophoneSlash /> : <Microphone />}
        muted={muted}
        aria-label={muted ? "Muted" : "Mute"}
        title={muted ? "Muted" : "Mute"}
        className="relative z-[1]"
        onClick={() => onMute?.()}
      />
      <RoundButton
        size="small"
        kind="end"
        icon={<PhoneDisconnect />}
        aria-label="End"
        title="End"
        className="relative z-[1]"
        onClick={() => onEnd?.()}
      />
    </>
  );

  if (rail) {
    return (
      <section aria-label="Call" className="flex flex-col items-center gap-2">
        <button
          type="button"
          aria-label={unfoldLabel}
          title={name}
          onClick={() => onUnfold?.()}
          className={join(
            "flex cursor-pointer rounded-full border-0 bg-transparent p-[0px] focus-visible:outline-accent",
            unfoldRing,
          )}
        >
          {face}
        </button>
        {buttons}
      </section>
    );
  }

  return (
    <section
      aria-label="Call"
      className={join(
        "relative flex select-none flex-col gap-2 rounded-lg border border-solid border-line bg-glass-solid p-2",
        "transition-[background-color] duration-fast ease-standard",
        "has-[[data-unfold]:hover]:bg-[color-mix(in_srgb,var(--glass-solid)_92%,var(--text))]",
        "has-[[data-unfold]:focus-visible]:outline-accent",
        unfoldRing,
      )}
    >
      {/* It covers the card, so its touch is the card's touch. */}
      <button
        type="button"
        data-unfold=""
        aria-label={unfoldLabel}
        onClick={() => onUnfold?.()}
        className="absolute inset-[0px] cursor-pointer rounded-[inherit] border-0 bg-transparent outline-none"
      />
      <div className="flex min-w-[0] items-center gap-2">
        <span aria-hidden="true" className="flex flex-none">
          {face}
        </span>
        <span className="flex min-w-[0] flex-1 flex-col">
          <span className="truncate type-body-strong text-text">{name}</span>
          <CallStateLine state={state} />
        </span>
      </div>
      <div className="flex justify-around">{buttons}</div>
    </section>
  );
}
