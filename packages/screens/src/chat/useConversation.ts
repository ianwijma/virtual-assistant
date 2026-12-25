import type {
  Bridge,
  ComposedCard as ComposedCardMessage,
  DeviceState,
} from "@heem/bridge";
import {
  type CardValues,
  ComposedCard,
  type ConversationEntry,
} from "@heem/ui";
import {
  createElement,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { addCard, type ConversationCard } from "./conversationCards";
import {
  type AssistantConversation,
  applyVoiceText,
  conversationEntries,
  conversationOf,
} from "./conversationLines";
import { useCardAnswers } from "./useCardAnswers";

/**
 * The live conversation with one assistant: the lines of `voice.text`, the
 * cards that came with them, what the device is doing and whether it is muted.
 * Memory only: it is sent and forgotten, the kept history comes later from
 * sync. `connected`: a signed-in session is open. Without one an answer cannot
 * go. `onCard`: called for each card as it arrives, also while Chat is closed.
 */
export function useConversation(
  bridge: Bridge,
  assistantId: string,
  connected = true,
  onCard?: (composed: ComposedCardMessage) => void,
) {
  const onCardRef = useRef(onCard);
  onCardRef.current = onCard;
  const [kept, setKept] = useState<AssistantConversation>({
    assistantId,
    lines: [],
    cards: [],
  });
  // Another assistant shows its own conversation, which starts empty.
  const { lines, cards } = useMemo(
    () => conversationOf(kept, assistantId),
    [kept, assistantId],
  );
  const [deviceState, setDeviceState] = useState<DeviceState>("idle");
  const [muted, setMuted] = useState(false);

  // Line numbers start at 1 again in each conversation: `voice.closed` ends one.
  const conversation = useRef(0);
  // What was entered on each card, so it is still there when Chat opens again.
  // In memory only: it is private.
  const enteredValues = useRef(new Map<string, CardValues>());

  const changeCards = useCallback(
    (change: (current: ConversationCard[]) => ConversationCard[]) =>
      // The conversation that is kept may not be the open one: a result or a
      // timer finds its card by id, and never changes whose conversation it is.
      setKept((current) => ({ ...current, cards: change(current.cards) })),
    [],
  );
  const { answer, answerAgain } = useCardAnswers(
    bridge,
    changeCards,
    connected,
  );

  // The assistant that was still at work when the person picked another one:
  // the cards of that answer are left out, as its lines are.
  const leftAtWork = useRef<string>(undefined);
  const atWork = useRef(false);
  const shownAssistant = useRef(assistantId);
  useEffect(() => {
    if (shownAssistant.current === assistantId) return;
    leftAtWork.current =
      atWork.current && shownAssistant.current !== ""
        ? shownAssistant.current
        : undefined;
    shownAssistant.current = assistantId;
  }, [assistantId]);

  useEffect(() => {
    const stops = [
      bridge.on("voice.text", (message) => {
        // Typed to an assistant that is no longer the one shown.
        if (message.typed_to !== undefined && message.typed_to !== assistantId)
          return;
        const number = conversation.current;
        setKept((current) => {
          const own = conversationOf(current, assistantId);
          return { ...own, lines: applyVoiceText(own.lines, message, number) };
        });
      }),
      // A wake phrase can call another assistant: its words show here, and so
      // do its cards.
      bridge.on("a2ui.card", (composed) => {
        if (composed.assistant === leftAtWork.current) return;
        setKept((current) => {
          const own = conversationOf(current, assistantId);
          return {
            ...own,
            cards: addCard(own.cards, composed, own.lines.length),
          };
        });
        onCardRef.current?.(composed);
      }),
      bridge.on("voice.state", (message) => {
        setDeviceState(message.state);
        setMuted(message.muted ?? false);
        atWork.current = message.state !== "idle";
        if (message.state === "idle") leftAtWork.current = undefined;
      }),
      bridge.on("voice.closed", () => {
        atWork.current = false;
        leftAtWork.current = undefined;
        conversation.current += 1;
        setDeviceState("idle");
        setMuted(false);
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, assistantId]);

  const entries: ConversationEntry[] = useMemo(
    () =>
      conversationEntries(lines, cards, ({ composed, state, refusal }) => {
        const cardId = composed.card_id;
        return createElement(ComposedCard, {
          messages: composed.a2ui_messages as Record<string, unknown>[],
          state,
          refusal,
          readEnteredValues: () => enteredValues.current.get(cardId),
          onValuesChange: (values) => enteredValues.current.set(cardId, values),
          onAnswer: (actionName, actionValues, values) =>
            answer(composed, actionName, actionValues, values),
          onAnswerAgain: () => answerAgain(cardId),
        });
      }),
    [lines, cards, answer, answerAgain],
  );

  const sendTyped = useCallback(
    (text: string) => {
      atWork.current = true;
      bridge.send("voice.typed", { assistant: assistantId, text });
    },
    [bridge, assistantId],
  );

  return { entries, deviceState, muted, sendTyped };
}
