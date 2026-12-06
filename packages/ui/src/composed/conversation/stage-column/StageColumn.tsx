import type { ReactNode } from "react";
import { cx } from "../../../core/shared/hooks";
import { Glass } from "../../../core/surface/Surface";
import { ChatBar, type ChatBarProps } from "../chat-bar/ChatBar";
import {
  Conversation,
  type ConversationProps,
} from "../conversation/Conversation";

export type StageColumnProps = {
  /** What was said. The column sets the small text size. */
  conversation: Omit<ConversationProps, "textSize">;
  /** The chat bar at the foot, in its glass-column form. */
  chatBar?: Omit<ChatBarProps, "inColumn">;
  /** The cards, as rows or one large plain card: a slot. */
  children?: ReactNode;
  /** Home cannot be reached: the line after the thread, and the bar off. */
  unreachable?: boolean;
  assistantName?: string;
  /** Floats at the right of a positioned stage, 12 from its edges. */
  docked?: boolean;
  className?: string;
};

/**
 * The glass column at the right of the stage: 30% of it, at least 320 and at
 * most 400. From the top: what was said, the cards, the chat bar. No heading.
 */
export function StageColumn({
  conversation,
  chatBar,
  children,
  unreachable,
  assistantName,
  docked,
  className,
}: StageColumnProps) {
  return (
    <Glass
      thick
      className={cx(
        "box-border flex min-h-[0] flex-col gap-2 p-3",
        docked
          ? "absolute top-3 right-3 bottom-3 w-[clamp(320px,30%,400px)]"
          : "w-full",
        className,
      )}
    >
      <Conversation
        {...conversation}
        textSize="small"
        unreachable={unreachable ?? conversation.unreachable}
        assistantName={assistantName ?? conversation.assistantName}
        className={cx("flex-1", conversation.className)}
      />
      {children ? (
        <div className="flex max-h-[45%] flex-none flex-col gap-2 overflow-y-auto [scrollbar-width:thin] [&>*]:flex-none">
          {children}
        </div>
      ) : null}
      <ChatBar
        {...chatBar}
        inColumn
        unreachable={unreachable ?? chatBar?.unreachable}
        className={cx("flex-none", chatBar?.className)}
      />
    </Glass>
  );
}
