import { ChatCircle, PhoneDisconnect } from "@heem/assets/icons";
import {
  type ConversationEntry,
  Dot,
  RoundButton,
  RoundButtonRow,
  StageColumn,
  TopBar,
  TopDock,
  WaitingCount,
} from "@heem/ui";
import type { ReactNode } from "react";
import { topBarOffset, useBannerRoom } from "../layout/NarrowPage";
import type { WidthClass } from "../layout/width";
import { useQuiet } from "../quiet/QuietProvider";
import { QuietTop } from "../quiet/QuietTop";
import { type AssistantChoice, AssistantNameMenu } from "./AssistantMenu";

export type AssistantScreenProps = {
  assistantName: string;
  /** The assistants of the home. With several, the name opens a menu of them. */
  assistants?: AssistantChoice[];
  assistantId?: string;
  onChooseAssistant?: (assistantId: string) => void;
  /** The top bar's end, narrow: the person's avatar, a core `Avatar` of size 32. */
  avatar?: ReactNode;
  onAvatar?: () => void;
  /** The whole figure. */
  figure: ReactNode;
  /** A card under the figure: full width on the phone, 380 px on the desktop. */
  belowFigure?: ReactNode;
  widthClass: WidthClass;
  /** Left out where a person can only type: nothing here then starts a call. */
  onStartCall?: () => void;
  /** Home cannot be reached: the puzzled line replaces the state line. */
  unreachable?: boolean;
  /** From 600: the glass column with the conversation is shown. */
  chatShown: boolean;
  /** The Chat button. Narrow it is there only without `onStartCall`. */
  onToggleChat: () => void;
  entries: ConversationEntry[];
  onSend: (text: string) => void;
  /** The words in the chat bar, when the app keeps them for each assistant. */
  draft?: string;
  onDraftChange?: (draft: string) => void;
  /** Present while a spoken conversation is open that is not a call: the End button. */
  onEnd?: () => void;
  /** From 600: a chip beside the name, such as the person the voice matched. */
  speakerChip?: ReactNode;
  /** The written "Tap or say Hey" line. A household tablet shows none. Default true. */
  wakeHintShown?: boolean;
};

/** The assistant's name, then "Ready", or the puzzled line while home is out of reach. */
function NameAndState({
  assistantName,
  unreachable,
  wakeHintShown,
}: {
  assistantName: string;
  unreachable?: boolean;
  wakeHintShown: boolean;
}) {
  return (
    <div className="flex flex-col items-center gap-2 text-center">
      <div className="flex flex-col items-center gap-[2px]">
        <span className="type-heading text-text">{assistantName}</span>
        {unreachable ? null : (
          <span className="inline-flex items-center gap-2 type-label text-text-2">
            <Dot kind="accent" />
            Ready
          </span>
        )}
      </div>
      {unreachable ? (
        <p className="m-0 rounded-lg bg-glass-solid px-4 py-2 type-body text-text">
          I cannot reach home right now.
        </p>
      ) : wakeHintShown ? (
        <p className="m-0 type-label text-text-2">
          Tap or say “Hey {assistantName}”
        </p>
      ) : null}
    </div>
  );
}

/**
 * Before a call: the whole figure, its name and "Ready", and how to start.
 * A touch on the figure starts a call. From 600 the name stands at the top
 * left with its caret, and a round Chat button shows the glass column.
 */
export function AssistantScreen({
  assistantName,
  assistants = [],
  assistantId = "",
  onChooseAssistant,
  avatar,
  onAvatar,
  figure,
  belowFigure,
  widthClass,
  onStartCall,
  unreachable,
  chatShown,
  onToggleChat,
  entries,
  onSend,
  draft,
  onDraftChange,
  onEnd,
  speakerChip,
  wakeHintShown: wakeHintAsked = true,
}: AssistantScreenProps) {
  const wakeHintShown = wakeHintAsked && onStartCall !== undefined;
  const { waitingCount } = useQuiet();
  const { bannerRef, style: bannerRoom } = useBannerRoom();
  const figureButton = !onStartCall ? (
    figure
  ) : (
    <button
      type="button"
      aria-label={`Talk to ${assistantName}`}
      onClick={onStartCall}
      className="flex max-h-full min-h-[0] max-w-full cursor-pointer items-center justify-center border-0 bg-transparent p-0"
    >
      {figure}
    </button>
  );

  const endButton = onEnd ? (
    <RoundButton
      kind="end"
      icon={<PhoneDisconnect />}
      caption="End"
      onClick={onEnd}
    />
  ) : null;
  const several = assistants.length > 1;
  const nameMenu = (className?: string) => (
    <AssistantNameMenu
      assistants={assistants}
      assistantId={assistantId}
      assistantName={assistantName}
      onChooseAssistant={onChooseAssistant}
      className={className}
    />
  );

  if (widthClass === "narrow") {
    return (
      <div
        className="absolute inset-[0px] flex flex-col items-center justify-center gap-5 px-3 pb-[calc(var(--s-16)+var(--s-8)+var(--safe-bottom,0px))]"
        style={{ ...bannerRoom, paddingTop: topBarOffset }}
      >
        <TopDock className="pt-[calc(0.75rem+var(--safe-top,0px))]! pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)]">
          <div className="relative mx-3">
            {/* The shared bar holds only a plain title: with several assistants
                the name and its caret are drawn over the bar's empty title. */}
            <TopBar
              title={several ? "" : assistantName}
              avatar={avatar}
              onAvatar={onAvatar}
              waitingCount={waitingCount}
            />
            {several ? (
              <div className="absolute inset-y-[0px] start-4 end-16 flex min-w-[0] items-center">
                {nameMenu("type-body-strong text-text")}
              </div>
            ) : null}
          </div>
          <QuietTop bannerRef={bannerRef} />
        </TopDock>
        <div className="flex min-h-[0] flex-1 items-center justify-center">
          {figureButton}
        </div>
        <NameAndState
          assistantName={assistantName}
          unreachable={unreachable}
          wakeHintShown={wakeHintShown}
        />
        {onStartCall ? null : (
          <RoundButton
            icon={<ChatCircle />}
            caption="Chat"
            onClick={onToggleChat}
          />
        )}
        {endButton}
        {belowFigure ? (
          <div className="w-full flex-none">{belowFigure}</div>
        ) : null}
      </div>
    );
  }

  return (
    <div className="relative h-full w-full overflow-hidden">
      <div
        className="absolute top-[0px] bottom-[0px] left-[0px] flex flex-col items-center gap-5 p-3"
        style={{
          right: chatShown
            ? "calc(clamp(320px, 30%, 400px) + var(--s-3))"
            : "0px",
        }}
      >
        <div className="flex w-full flex-none items-center gap-3 type-heading text-text">
          {nameMenu()}
          {speakerChip}
          {waitingCount ? (
            <WaitingCount count={waitingCount} form="wide" />
          ) : null}
        </div>
        <div className="flex min-h-[0] flex-1 items-center justify-center">
          {figureButton}
        </div>
        <NameAndState
          assistantName={assistantName}
          unreachable={unreachable}
          wakeHintShown={wakeHintShown}
        />
        {belowFigure ? (
          <div className="w-[380px] max-w-full flex-none">{belowFigure}</div>
        ) : null}
        <RoundButtonRow>
          <RoundButton
            icon={<ChatCircle />}
            caption="Chat"
            on={chatShown}
            onClick={onToggleChat}
          />
          {endButton}
        </RoundButtonRow>
      </div>
      {chatShown ? (
        <StageColumn
          docked
          conversation={{ entries }}
          chatBar={{
            value: draft,
            onValueChange: onDraftChange,
            onSend,
            placeholder: `Message ${assistantName}`,
          }}
          unreachable={unreachable}
        />
      ) : null}
    </div>
  );
}
