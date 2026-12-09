import { CaretDown, ChatCircle } from "@heem/assets/icons";
import {
  type ConversationEntry,
  Dot,
  Icon,
  RoundButton,
  StageColumn,
} from "@heem/ui";
import type { ReactNode } from "react";
import type { WidthClass } from "../layout/width";

export type AssistantScreenProps = {
  assistantName: string;
  /** The whole figure. */
  figure: ReactNode;
  widthClass: WidthClass;
  onStartCall: () => void;
  /** Home cannot be reached: the puzzled line replaces the state line. */
  unreachable?: boolean;
  /** From 600: the glass column with the conversation is shown. */
  chatShown: boolean;
  onToggleChat: () => void;
  entries: ConversationEntry[];
  onSend: (text: string) => void;
};

/** The assistant's name, then "Ready", or the puzzled line while home is out of reach. */
function NameAndState({
  assistantName,
  unreachable,
}: {
  assistantName: string;
  unreachable?: boolean;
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
      ) : (
        <p className="m-0 type-label text-text-2">
          Tap or say “Hey {assistantName}”
        </p>
      )}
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
  figure,
  widthClass,
  onStartCall,
  unreachable,
  chatShown,
  onToggleChat,
  entries,
  onSend,
}: AssistantScreenProps) {
  const figureButton = (
    <button
      type="button"
      aria-label={`Talk to ${assistantName}`}
      onClick={onStartCall}
      className="flex max-h-full min-h-[0] max-w-full cursor-pointer items-center justify-center border-0 bg-transparent p-0"
    >
      {figure}
    </button>
  );

  if (widthClass === "narrow") {
    return (
      <div className="absolute inset-[0px] flex flex-col items-center justify-center gap-5 px-3 pt-4 pb-[calc(var(--s-16)+var(--s-8))]">
        <div className="flex min-h-[0] flex-1 items-center justify-center">
          {figureButton}
        </div>
        <NameAndState assistantName={assistantName} unreachable={unreachable} />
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
        <div className="flex w-full flex-none items-center gap-1 type-heading text-text">
          {assistantName}
          <Icon icon={CaretDown} small />
        </div>
        <div className="flex min-h-[0] flex-1 items-center justify-center">
          {figureButton}
        </div>
        <NameAndState assistantName={assistantName} unreachable={unreachable} />
        <RoundButton
          icon={<ChatCircle />}
          caption="Chat"
          on={chatShown}
          onClick={onToggleChat}
        />
      </div>
      {chatShown ? (
        <StageColumn docked conversation={{ entries }} chatBar={{ onSend }} />
      ) : null}
    </div>
  );
}
