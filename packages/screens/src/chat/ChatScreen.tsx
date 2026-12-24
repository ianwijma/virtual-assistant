import { EnvelopeSimple, X } from "@heem/assets/icons";
import {
  Button,
  ChatBar,
  type ChatTextSize,
  Conversation,
  type ConversationEntry,
  FoldedCall,
  type FoldedCallProps,
  Icon,
  List,
  ListColumn,
  type ListColumnGroup,
  Row,
  TopBar,
  WaitingCount,
} from "@heem/ui";
import {
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { type AssistantChoice, AssistantNameMenu } from "../assistant";
import type { WidthClass } from "../layout/width";
import { useQuiet } from "../quiet/QuietProvider";
import { QuietTop } from "../quiet/QuietTop";
import { conversationWhen, groupConversationsByDay } from "./conversationDays";

/** An earlier conversation, for the list. */
export type ConversationSummary = {
  conversationId: string;
  title: string;
  /** When the last words were said, in milliseconds. */
  lastAt: number;
};

export type ChatScreenProps = {
  assistantName: string;
  /** The assistants of the home. With several, the name opens a menu of them. */
  assistants?: AssistantChoice[];
  assistantId?: string;
  onChooseAssistant?: (assistantId: string) => void;
  /** Home cannot be reached: the chat bar is off. */
  unreachable?: boolean;
  entries: ConversationEntry[];
  /** The assistant hears the person: "Listening..." under the last bubble. */
  listening?: boolean;
  widthClass: WidthClass;
  /** Earlier conversations, listed by day. */
  conversations: ConversationSummary[];
  openConversationId?: string;
  onOpenConversation?: (conversationId: string) => void;
  onNewConversation?: () => void;
  onSend: (text: string) => void;
  /** The chat bar's call button. */
  onCall?: () => void;
  /** Present while a call is on: the call folded into the chat. */
  foldedCall?: FoldedCallProps;
  /** The size of the chat text. Left out: medium. */
  textSize?: ChatTextSize;
  /** The email the next words are about: a row just above the chat bar. */
  about?: { from: string; subject: string };
  /** The cross of that row. */
  onDropAbout?: () => void;
  /** The words in the chat bar, when the app keeps them. */
  draft?: string;
  onDraftChange?: (draft: string) => void;
  /** A short notice above the chat bar. */
  notice?: ReactNode;
};

const foldMilliseconds = 240;

/**
 * Wraps the folded call and animates it in when it mounts: it slides down
 * from the top and grows to its size, ease-out, 240 ms. Not with reduced
 * motion.
 */
function FoldIn({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const node = box.current;
    if (!node || typeof node.animate !== "function") return;
    const reduced =
      window.matchMedia("(prefers-reduced-motion: reduce)").matches ||
      node.closest(".reduced-motion") !== null;
    if (reduced) return;
    const animation = node.animate(
      [
        { transform: "translateY(-24px) scale(0.92)", opacity: 0 },
        { transform: "translateY(0) scale(1)", opacity: 1 },
      ],
      { duration: foldMilliseconds, easing: "ease-out" },
    );
    return () => animation.cancel();
  }, []);
  return (
    <div ref={box} style={{ transformOrigin: "top center" }}>
      {children}
    </div>
  );
}

/**
 * The chat. Narrow it is one column: the folded call or a top bar with a
 * back link to the conversations, the thread and the chat bar. From 600 it
 * is the list of conversations beside the thread.
 */
export function ChatScreen({
  assistantName,
  assistants = [],
  assistantId = "",
  onChooseAssistant,
  unreachable,
  entries,
  listening,
  widthClass,
  conversations,
  openConversationId,
  onOpenConversation,
  onNewConversation,
  onSend,
  onCall,
  foldedCall,
  textSize,
  about,
  onDropAbout,
  draft,
  onDraftChange,
  notice,
}: ChatScreenProps) {
  const { waitingCount } = useQuiet();
  // Narrow only: the list of conversations in place of the thread.
  const [listShown, setListShown] = useState(false);
  // Reply and Ask a question put the cursor in the bar.
  const bar = useRef<HTMLDivElement>(null);
  // Each press gives a new `about`, also for the email already named.
  useEffect(() => {
    if (about) bar.current?.querySelector("textarea")?.focus();
  }, [about]);
  const narrow = widthClass === "narrow";
  const several = assistants.length > 1;
  const now = Date.now();
  const nameMenu = (className?: string) => (
    <AssistantNameMenu
      assistants={assistants}
      assistantId={assistantId}
      assistantName={assistantName}
      onChooseAssistant={onChooseAssistant}
      className={className}
    />
  );

  const groups: ListColumnGroup[] = groupConversationsByDay(
    conversations,
    now,
  ).map((day) => ({
    id: day.label,
    label: day.label,
    items: day.conversations.map((conversation) => ({
      id: conversation.conversationId,
      title: conversation.title,
      description: conversationWhen(conversation.lastAt, now),
    })),
  }));

  const list = (className?: string) => (
    <ListColumn
      title="Conversations"
      groups={groups}
      selectedId={openConversationId}
      onSelect={(conversationId) => {
        onOpenConversation?.(conversationId);
        setListShown(false);
      }}
      addLabel="New conversation"
      onAdd={() => {
        onNewConversation?.();
        setListShown(false);
      }}
      emptyLine="No conversations yet."
      className={className}
    />
  );

  const thread = (
    <>
      <Conversation
        entries={entries}
        listening={listening}
        textSize={textSize}
        className="min-h-[0] flex-1"
      />
      {notice}
      {about ? (
        <List kind="float" className="flex-none">
          <Row
            float
            leading={<Icon icon={EnvelopeSimple} />}
            title={about.from}
            description={about.subject}
            end={
              <Button
                kind="quiet"
                size="small"
                iconOnly
                aria-label="Drop this email"
                onClick={onDropAbout}
              >
                <Icon icon={X} small />
              </Button>
            }
          />
        </List>
      ) : null}
      <div ref={bar} className="flex-none">
        <ChatBar
          value={draft}
          onValueChange={onDraftChange}
          onSend={onSend}
          onCall={onCall}
          unreachable={unreachable}
          placeholder={`Message ${assistantName}`}
        />
      </div>
    </>
  );

  const folded = foldedCall ? (
    <FoldIn>
      <FoldedCall {...foldedCall} />
    </FoldIn>
  ) : null;

  if (narrow) {
    if (listShown) {
      return (
        <div className="absolute inset-[0px] flex flex-col pt-[calc(0.75rem+var(--safe-top,0px))] pr-[calc(0.75rem+var(--safe-right,0px))] pb-[calc(var(--s-16)+var(--s-8)+var(--safe-bottom,0px))] pl-[calc(0.75rem+var(--safe-left,0px))]">
          <QuietTop className="-mx-3" />
          {list("h-full w-full! min-h-[0]")}
        </div>
      );
    }
    return (
      <div className="absolute inset-[0px] flex flex-col gap-2 pt-[calc(0.75rem+var(--safe-top,0px))] pr-[calc(0.75rem+var(--safe-right,0px))] pb-[calc(var(--s-16)+var(--s-8)+var(--safe-bottom,0px))] pl-[calc(0.75rem+var(--safe-left,0px))]">
        {folded ?? (
          <div className="relative">
            {/* The shared bar holds only a plain title: with several assistants
                the name and its caret are drawn over the bar's empty title. */}
            <TopBar
              title={several ? "" : assistantName}
              backLabel="Conversations"
              onBack={() => setListShown(true)}
              waitingCount={waitingCount}
            />
            {several ? (
              <div className="pointer-events-none absolute inset-y-[0px] start-16 end-16 flex items-center justify-center">
                <div className="pointer-events-auto flex min-w-[0] max-w-full">
                  {nameMenu("type-body-strong text-text")}
                </div>
              </div>
            ) : null}
          </div>
        )}
        <QuietTop className="-mx-3" />
        {thread}
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-[0] gap-3 p-3">
      {list("h-full")}
      <div className="flex min-h-[0] min-w-[0] flex-1 flex-col gap-2">
        {folded}
        <div className="type-heading flex flex-none items-center gap-3 px-2 py-1">
          {nameMenu()}
          {waitingCount ? (
            <WaitingCount count={waitingCount} form="wide" />
          ) : null}
        </div>
        {thread}
      </div>
    </div>
  );
}
