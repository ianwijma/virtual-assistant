import {
  ChatCircle,
  ClosedCaptioning,
  Microphone,
  MicrophoneSlash,
  PhoneDisconnect,
} from "@heem/assets/icons";
import type { HTMLAttributes } from "react";
import {
  RoundButton,
  RoundButtonRow,
  type RoundButtonSize,
} from "../../../core/round-button/RoundButton";
import { cx as join } from "../../../core/shared/hooks";

export type CallControlsSize = RoundButtonSize;

export type CallCaptions = {
  /** The words already said, lighter. */
  said?: string;
  /** The words of the moment, in full strength. */
  now: string;
};

export type CallCaptionsLineProps = HTMLAttributes<HTMLDivElement> &
  CallCaptions & {
    /** Read across a room: heading type, up to 448 wide. */
    far?: boolean;
    /** Where blur is not possible: flat glass. */
    fallback?: "no-blur";
  };

/** What the assistant says, on a small glass ground between the figure and the buttons. */
export function CallCaptionsLine({
  said,
  now,
  far,
  fallback,
  className,
  ...rest
}: CallCaptionsLineProps) {
  return (
    <div
      // The words of a reply in Arabic or Hebrew run the other way.
      dir="auto"
      className={join(
        "rounded-lg border border-solid border-glass-edge bg-glass text-center text-text [overflow-wrap:anywhere]",
        "shadow-[var(--shadow-1),inset_0_1px_0_var(--glass-edge)]",
        "backdrop-blur-glass backdrop-saturate-[var(--glass-saturate)]",
        "supports-[not(backdrop-filter:blur(1px))]:backdrop-filter-none",
        "supports-[not(backdrop-filter:blur(1px))]:bg-glass-flat",
        "[@media(prefers-reduced-transparency:reduce)]:backdrop-filter-none",
        "[@media(prefers-reduced-transparency:reduce)]:bg-glass-solid",
        far
          ? "max-w-[448px] px-5 py-3 type-heading"
          : "max-w-[320px] px-4 py-2 type-body",
        fallback === "no-blur" && "backdrop-filter-none bg-glass-flat",
        className,
      )}
      {...rest}
    >
      {said ? <span className="text-text-2">{said} </span> : null}
      {now}
    </div>
  );
}

export type CallCaptionsButtonProps = {
  /** The line of words is shown. */
  on?: boolean;
  /** Out of reach: home cannot be reached. */
  disabled?: boolean;
  /** The same size as the round buttons on its screen. */
  size?: CallControlsSize;
  onClick?: () => void;
  className?: string;
};

/** The captions button, at the top right of the call. */
export function CallCaptionsButton({
  on,
  disabled,
  size = "regular",
  onClick,
  className,
}: CallCaptionsButtonProps) {
  return (
    <RoundButton
      size={size}
      icon={<ClosedCaptioning />}
      caption="Captions"
      on={on}
      disabled={disabled}
      onClick={onClick}
      className={className}
    />
  );
}

export type CallControlsProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children"
> & {
  /** Regular on a phone and the voice page, large on a tablet. */
  size?: Exclude<CallControlsSize, "small">;
  /** The microphone is muted: the slashed microphone, and the word says Muted. */
  muted?: boolean;
  /** The conversation or the column is shown: Chat is on. */
  chatShown?: boolean;
  /** Home cannot be reached: only Chat works. */
  unreachable?: boolean;
  /** The line of words shown above the buttons. Without it there is none. */
  captions?: CallCaptions;
  /** Where blur is not possible: the line of words is flat glass. */
  fallback?: "no-blur";
  onMute?: () => void;
  onChat?: () => void;
  onEnd?: () => void;
};

/** The foot of a call: the line of words, when on, above Mute, Chat and End. */
export function CallControls({
  size = "regular",
  muted,
  chatShown,
  unreachable,
  captions,
  fallback,
  onMute,
  onChat,
  onEnd,
  className,
  ...rest
}: CallControlsProps) {
  const large = size === "large";
  return (
    <div
      className={join("flex flex-col items-center gap-4 px-3", className)}
      {...rest}
    >
      {captions ? (
        <CallCaptionsLine far={large} fallback={fallback} {...captions} />
      ) : null}
      <RoundButtonRow large={large}>
        <RoundButton
          size={size}
          icon={muted ? <MicrophoneSlash /> : <Microphone />}
          caption={muted ? "Muted" : "Mute"}
          muted={muted}
          disabled={unreachable}
          onClick={onMute}
        />
        <RoundButton
          size={size}
          icon={<ChatCircle />}
          caption="Chat"
          on={chatShown}
          onClick={onChat}
        />
        <RoundButton
          size={size}
          kind="end"
          icon={<PhoneDisconnect />}
          caption="End"
          disabled={unreachable}
          onClick={onEnd}
        />
      </RoundButtonRow>
    </div>
  );
}
