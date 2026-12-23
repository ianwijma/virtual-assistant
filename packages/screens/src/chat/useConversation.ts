import type { Bridge, DeviceState } from "@heem/bridge";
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
import {
  addCard,
  answerNotSent,
  answerSent,
  answerSettled,
  answersLost,
  type ConversationCard,
} from "./conversationCards";
import {
  type AssistantConversation,
  applyVoiceText,
  conversationEntries,
  conversationOf,
} from "./conversationLines";

/**
 * How long an answer may go without a result before its card can be used
 * again. The server first finishes the turn that is running, so it is not short.
 */
const answerWaitMs = 30_000;

type AnswerUnderWay = {
  cardId: string;
  timer: ReturnType<typeof setTimeout>;
};

/**
 * The live conversation with one assistant: the lines of `voice.text`, the
 * cards it composed, what the device is doing and whether it is muted. Memory
 * only: it is sent and forgotten, the kept history comes later from sync.
 * `connected`: a signed-in session is open. Without one an answer cannot go.
 */
export function useConversation(
  bridge: Bridge,
  assistantId: string,
  connected = true,
) {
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
  // The cards whose answer is on its way, by the id of the message.
  const answersUnderWay = useRef(new Map<number, AnswerUnderWay>());
  /** Stops waiting for the answers of one card, or of all. */
  const stopWaiting = useCallback((cardId?: string) => {
    for (const [message, answer] of answersUnderWay.current) {
      if (cardId !== undefined && answer.cardId !== cardId) continue;
      clearTimeout(answer.timer);
      answersUnderWay.current.delete(message);
    }
  }, []);
  useEffect(() => () => stopWaiting(), [stopWaiting]);

  const changeCards = useCallback(
    (change: (current: ConversationCard[]) => ConversationCard[]) =>
      setKept((current) => {
        const own = conversationOf(current, assistantId);
        return { ...own, cards: change(own.cards) };
      }),
    [assistantId],
  );

  useEffect(() => {
    const loseAnswers = () => {
      stopWaiting();
      changeCards(answersLost);
    };
    const stops = [
      bridge.on("voice.text", (message) => {
        const number = conversation.current;
        setKept((current) => {
          const own = conversationOf(current, assistantId);
          return { ...own, lines: applyVoiceText(own.lines, message, number) };
        });
      }),
      bridge.on("a2ui.card", (composed) => {
        // Another assistant's card does not belong in this conversation.
        if (composed.assistant !== assistantId) return;
        setKept((current) => {
          const own = conversationOf(current, assistantId);
          return {
            ...own,
            cards: addCard(own.cards, composed, own.lines.length),
          };
        });
      }),
      // Also counts when the card is no longer waiting for it.
      bridge.on("a2ui.answer_result", ({ card_id, outcome }) => {
        stopWaiting(card_id);
        changeCards((current) => answerSettled(current, card_id, outcome));
      }),
      // The server took no message of this kind from this device.
      bridge.on("permission.denied", (_, envelope) => {
        if (answersUnderWay.current.has(envelope.re ?? -1)) loseAnswers();
      }),
      bridge.on("session.connect_failed", loseAnswers),
      bridge.on("session.welcome", loseAnswers),
      bridge.on("voice.state", (message) => {
        setDeviceState(message.state);
        setMuted(message.muted ?? false);
      }),
      bridge.on("voice.closed", () => {
        conversation.current += 1;
        setDeviceState("idle");
        setMuted(false);
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, assistantId, changeCards, stopWaiting]);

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
          onAnswer: (actionName, actionValues, values) => {
            // A second press before the first is drawn sends nothing.
            const underWay = [...answersUnderWay.current.values()];
            if (underWay.some((answer) => answer.cardId === cardId)) return;
            if (!connected) {
              changeCards((current) => answerNotSent(current, cardId));
              return;
            }
            changeCards((current) => answerSent(current, cardId));
            const message = bridge.send("a2ui.answer", {
              card_id: cardId,
              assistant: composed.assistant,
              action_name: actionName,
              action_values: actionValues,
              entered_values: values,
            });
            const timer = setTimeout(() => {
              stopWaiting(cardId);
              changeCards((current) => answerNotSent(current, cardId));
            }, answerWaitMs);
            answersUnderWay.current.set(message, { cardId, timer });
          },
        });
      }),
    [bridge, lines, cards, changeCards, stopWaiting, connected],
  );

  const sendTyped = useCallback(
    (text: string) => {
      bridge.send("voice.typed", { assistant: assistantId, text });
    },
    [bridge, assistantId],
  );

  return { entries, deviceState, muted, sendTyped };
}
