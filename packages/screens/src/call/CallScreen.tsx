import {
  type CallCaptions,
  CallCaptionsButton,
  CallControls,
  CallHeader,
  type CallPerson,
  type CallState,
} from "@heem/ui";
import type { ReactNode } from "react";
import { useQuiet } from "../quiet/QuietProvider";
import { useUnfold } from "./useUnfold";

export type CallScreenProps = {
  assistantName: string;
  /** The whole figure. */
  figure: ReactNode;
  state: CallState;
  /** The length of the call, such as "02:14". */
  time?: string;
  /** The recognised person, for the chip in the header. */
  person?: CallPerson;
  /** A chip of the caller's own under the header, on a household device. */
  speakerChip?: ReactNode;
  muted: boolean;
  captionsOn?: boolean;
  /** The assistant's words of the moment, shown when captions are on. */
  caption?: CallCaptions;
  onToggleCaptions?: () => void;
  onMute: () => void;
  onChat: () => void;
  onEnd: () => void;
};

/**
 * The call on a phone: the header centred at the top, the whole figure in
 * the room between, Mute, Chat and End just above the tab bar. Muted darkens
 * the figure.
 */
export function CallScreen({
  assistantName,
  figure,
  state,
  time,
  person,
  speakerChip,
  muted,
  captionsOn,
  caption,
  onToggleCaptions,
  onMute,
  onChat,
  onEnd,
}: CallScreenProps) {
  const figureRef = useUnfold<HTMLDivElement>();
  // The call has no `QuietTop`: the out-of-reach banner is not for it.
  const { notice } = useQuiet();
  return (
    <div className="absolute inset-[0px] flex flex-col pt-[calc(var(--s-4)+var(--safe-top,0px))] pr-[var(--safe-right,0px)] pb-[calc(var(--s-16)+var(--s-8)+var(--safe-bottom,0px))] pl-[var(--safe-left,0px)]">
      {/* Above the figure, so that the chip's menu lies over it. */}
      <div className="relative z-10 flex-none px-3">
        <CallHeader
          name={assistantName}
          state={muted ? "muted" : state}
          time={time}
          person={person}
        />
        {speakerChip ? (
          <div className="mt-2 flex justify-center">{speakerChip}</div>
        ) : null}
        {notice ? <div className="mt-2">{notice}</div> : null}
        <div className="absolute top-[0px] right-3">
          <CallCaptionsButton on={captionsOn} onClick={onToggleCaptions} />
        </div>
      </div>
      <div className="flex min-h-[0] flex-1 items-center justify-center px-3">
        <div
          ref={figureRef}
          className={
            muted
              ? "flex max-h-full max-w-full items-center justify-center brightness-50 saturate-50 transition-[filter] duration-base"
              : "flex max-h-full max-w-full items-center justify-center transition-[filter] duration-base"
          }
        >
          {figure}
        </div>
      </div>
      <CallControls
        muted={muted}
        captions={captionsOn ? caption : undefined}
        onMute={onMute}
        onChat={onChat}
        onEnd={onEnd}
      />
    </div>
  );
}
