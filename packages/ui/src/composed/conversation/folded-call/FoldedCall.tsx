import {
  Microphone,
  MicrophoneSlash,
  PhoneDisconnect,
} from "@heem/assets/icons";
import type { HTMLAttributes, ReactNode } from "react";
import { LevelBars } from "../../../core/progress/Progress";
import { RoundButton } from "../../../core/round-button/RoundButton";
import { cx as join } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";
import { CallStateLine } from "../call-header/CallHeader";
import type { CallState } from "../call-header/callState";

export type FoldedCallProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children" | "onClick"
> & {
  /** The animated face view of the figure, 44 high. The figure package owns it. */
  face: ReactNode;
  /** The assistant's name. */
  name: string;
  /** What the call is doing. Muted rests the level and slashes the microphone. */
  state: Extract<
    CallState,
    "ready" | "listening" | "speaking" | "thinking" | "asking" | "muted"
  >;
  /** A touch on the header unfolds the call to the full figure. */
  onUnfold?: () => void;
  onMute?: () => void;
  onEnd?: () => void;
  /** Where blur is not possible: flat glass. */
  fallback?: "no-blur";
};

const levelHeights = [40, 90, 60, 100, 50];

/**
 * The call folded into a glass header above the chat, where the top bar would
 * be: the face, the name and state, a small sound level, and a small Mute and
 * End. The whole header is one touch target; Mute and End do not unfold it.
 */
export function FoldedCall({
  face,
  name,
  state,
  onUnfold,
  onMute,
  onEnd,
  fallback,
  className,
  ...rest
}: FoldedCallProps) {
  const muted = state === "muted";
  return (
    <Glass
      fallback={fallback}
      className={join(
        "relative flex select-none items-center gap-3 px-3 py-2 rounded-xl!",
        "transition-[scale,background-color] duration-fast ease-[var(--spring),var(--ease)]",
        // The unfold button covers the header: its touch is the header's touch.
        "hover:bg-glass-thick active:bg-glass-thick has-[[data-unfold]:active]:scale-[0.99]",
        "motion-reduce:has-[[data-unfold]:active]:scale-[1] in-[.reduced-motion]:has-[[data-unfold]:active]:scale-[1]",
        "outline-solid outline-transparent outline-focus outline-offset-focus has-[[data-unfold]:focus-visible]:outline-accent",
        className,
      )}
      {...rest}
    >
      <button
        type="button"
        data-unfold=""
        aria-label={`${name}, unfold the call`}
        onClick={() => onUnfold?.()}
        className="absolute inset-[0px] cursor-pointer rounded-[inherit] border-0 bg-transparent outline-none"
      />
      <span
        aria-hidden="true"
        className="flex h-[calc(var(--s-10)+var(--s-1))] flex-none items-center"
      >
        {face}
      </span>
      <span className="flex min-w-[0] flex-1 flex-col items-start gap-[2px] text-left">
        <span className="max-w-full overflow-hidden text-ellipsis whitespace-nowrap type-body-strong text-text">
          {name}
        </span>
        <CallStateLine state={state} />
      </span>
      <LevelBars
        className="flex-none"
        speaking={state === "speaking"}
        heights={levelHeights}
      />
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
    </Glass>
  );
}
