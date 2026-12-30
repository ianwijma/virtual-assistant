import { List } from "@heem/assets/icons";
import {
  Backdrop,
  CallCaptionsButton,
  CallControls,
  CallHeader,
  type ChatTextSize,
  type ConversationEntry,
  RoundButton,
  StageColumn,
} from "@heem/ui";
import { useState } from "react";
import { QuietTop } from "../quiet/QuietTop";
import type { CallScreenProps } from "./CallScreen";
import { useUnfold } from "./useUnfold";

export type StageScreenProps = CallScreenProps & {
  /** The column with the conversation is shown. */
  chatShown: boolean;
  entries: ConversationEntry[];
  /** The call has no microphone: the person can only type. */
  microphoneMissing?: boolean;
  /** The text size of the chat column (the saved chat text size); small when not given. */
  textSize?: ChatTextSize;
  onSend: (text: string) => void;
  /** The words in the chat bar, when the app keeps them for each assistant. */
  draft?: string;
  onDraftChange?: (draft: string) => void;
  /** The app's side bar: slides in over the dimmed stage. `hide` puts it away again. */
  sideBar?: (hide: () => void) => React.ReactNode;
  /** A chip beside the assistant's name, such as the person the voice matched (the tablet). */
  speakerChip?: React.ReactNode;
};

// The column is 30% of the window, 320 to 400, 12 in from the edges.
const columnSpace = "calc(clamp(320px, 30%, 400px) + var(--s-3))";

/**
 * The stage, from 600 wide: it fills the window. The figure part is on the
 * left, the glass column on the right when the chat is shown.
 */
export function StageScreen({
  assistantName,
  figure,
  state,
  time,
  person,
  muted,
  captionsOn,
  caption,
  onToggleCaptions,
  onMute,
  onChat,
  onEnd,
  chatShown,
  entries,
  microphoneMissing,
  textSize,
  onSend,
  draft,
  onDraftChange,
  sideBar,
  speakerChip,
}: StageScreenProps) {
  const [sideBarShown, setSideBarShown] = useState(false);
  const figureRef = useUnfold<HTMLDivElement>();
  return (
    <Backdrop className="relative h-[calc(100dvh-var(--away-bar-h,0px))] w-full overflow-hidden">
      <div
        className="absolute top-[var(--safe-top,0px)] bottom-[var(--safe-bottom,0px)] left-[var(--safe-left,0px)] flex flex-col pb-4"
        style={{
          right: `calc(${chatShown ? columnSpace : "0px"} + var(--safe-right, 0px))`,
        }}
      >
        <QuietTop />
        <div className="relative flex flex-none items-center gap-3 p-3">
          {sideBar ? (
            <RoundButton
              size="small"
              icon={<List />}
              aria-label="Show the side bar"
              onClick={() => setSideBarShown(true)}
            />
          ) : null}
          <CallHeader
            wide
            name={assistantName}
            state={muted ? "muted" : state}
            time={time}
            person={person}
          />
          {speakerChip}
          <div className="absolute top-3 right-3">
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
          chatShown={chatShown}
          captions={captionsOn ? caption : undefined}
          onMute={onMute}
          onChat={onChat}
          onEnd={onEnd}
        />
      </div>
      {chatShown ? (
        <StageColumn
          docked
          className="mt-[var(--safe-top,0px)] mr-[var(--safe-right,0px)] mb-[var(--safe-bottom,0px)]"
          conversation={{ entries, textSize, microphoneMissing }}
          chatBar={{
            value: draft,
            onValueChange: onDraftChange,
            onSend,
            placeholder: `Message ${assistantName}`,
          }}
        />
      ) : null}
      {sideBar && sideBarShown ? (
        <>
          <button
            type="button"
            aria-label="Hide the side bar"
            className="absolute inset-[0px] z-10 cursor-default border-0 bg-[color-mix(in_srgb,black_40%,transparent)]"
            onClick={() => setSideBarShown(false)}
          />
          <div className="absolute top-[calc(var(--s-3)+var(--safe-top,0px))] bottom-[calc(var(--s-3)+var(--safe-bottom,0px))] left-[calc(var(--s-3)+var(--safe-left,0px))] z-20 flex">
            {sideBar(() => setSideBarShown(false))}
          </div>
        </>
      ) : null}
    </Backdrop>
  );
}
