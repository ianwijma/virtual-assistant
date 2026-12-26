import type {
  Bridge,
  ComposedCard as ComposedCardMessage,
  CardValues as ComposedCardValues,
  DeviceState,
} from "@heem/bridge";
import {
  type CardInUse,
  type CardValues,
  ComposedCard,
  type ConversationEntry,
  canShowLarge,
  forgetEntered,
} from "@heem/ui";
import {
  createElement,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { captionWords } from "../call/captionWords";
import {
  addCard,
  type ConversationCard,
  firstValuesOf,
  giveNewValues,
  moveToEnd,
  placesOf,
  withNewValues,
} from "./conversationCards";
import {
  type AssistantConversation,
  applyToolsUsed,
  applyVoiceText,
  conversationEntries,
  conversationOf,
} from "./conversationLines";
import { useCardAnswers } from "./useCardAnswers";

/** How long a card that was asked for stays large, when nobody chose. */
export const DEFAULT_LARGE_SECONDS = 10;

type LargeCard = {
  cardId: string;
  /** How long it stays large untouched. 0: only until its words are left. */
  milliseconds: number;
  leftMs: { current: number };
};

export type ConversationOptions = {
  /** False takes the advanced lines away that the server sent before. */
  advanced?: boolean;
  /** How long a card that was asked for stays large. */
  largeSeconds?: number;
  /** Called once for each card, when a person can first see it. */
  onCardSeen?: (card: HTMLElement) => void;
};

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
  {
    advanced = true,
    largeSeconds = DEFAULT_LARGE_SECONDS,
    onCardSeen,
  }: ConversationOptions = {},
) {
  const onCardRef = useRef(onCard);
  onCardRef.current = onCard;
  const onCardSeenRef = useRef(onCardSeen);
  onCardSeenRef.current = onCardSeen;
  const largeMs = useRef(0);
  largeMs.current = largeSeconds * 1000;
  // The conversation shown, and those of other assistants that are not let go
  // yet: see `changeConversation`.
  const [kept, setKept] = useState<AssistantConversation[]>([]);
  const keptNow = useRef(kept);
  keptNow.current = kept;
  // The newest card, while it is large, and those before it that hold words
  // which are not sent yet.
  const [largeCards, setLargeCards] = useState<LargeCard[]>([]);
  // What a person does with each card that is drawn now.
  const cardsInUse = useRef(new Map<string, CardInUse>());
  const seenCards = useRef(new Set<string>());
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
      setKept((current) =>
        current.map((one) => ({ ...one, cards: change(one.cards) })),
      ),
    [],
  );
  const { answer, answerAgain } = useCardAnswers(
    bridge,
    changeCards,
    connected,
  );

  // The assistants that were given something to answer and have not finished.
  const atWork = useRef(new Set<string>());
  // The assistants that said something while another one was shown, until they
  // are shown.
  const unseen = useRef(new Set<string>());
  useEffect(() => {
    unseen.current.delete(assistantId);
  }, [assistantId]);

  useEffect(() => {
    // Change the conversation of one assistant. Words in the one shown let go
    // of the others, but not of one whose answer still comes in or was not
    // shown yet: going to it shows all of it.
    const changeConversation = (
      whose: string,
      change: (own: AssistantConversation) => AssistantConversation,
    ) => {
      if (whose !== assistantId) unseen.current.add(whose);
      const stay = new Set([...atWork.current, ...unseen.current]);
      setKept((current) => [
        ...current.filter(
          (one) =>
            one.assistantId !== whose &&
            (whose !== assistantId || stay.has(one.assistantId)),
        ),
        change(conversationOf(current, whose)),
      ]);
    };
    const changeKept = (
      change: (one: AssistantConversation) => AssistantConversation,
    ) => setKept((current) => current.map(change));
    /** Puts new values in a card. False when it cannot take them any more. */
    const showNewValues = (
      { card_id, a2ui_messages, expires_after_ms }: ComposedCardValues,
      arrivedAt: number,
    ): boolean => {
      const card = keptNow.current
        .flatMap((one) => one.cards)
        .find((one) => one.composed.card_id === card_id);
      // An answer that is on its way holds what the card shows now. And the
      // assistant was told already that values which come late are not shown.
      const isLate = performance.now() - arrivedAt > expires_after_ms;
      if (card?.state !== "open" || isLate) return false;
      const newValues = withNewValues(
        enteredValues.current.get(card_id) ?? firstValuesOf(card.composed),
        a2ui_messages,
      );
      enteredValues.current.set(card_id, newValues);
      forgetEntered(
        card.composed.a2ui_messages as Record<string, unknown>[],
        placesOf(a2ui_messages),
      );
      changeKept((one) => ({
        ...one,
        cards: giveNewValues(one.cards, card_id, newValues),
      }));
      return true;
    };
    const stops = [
      bridge.on("voice.text", (message) => {
        const number = conversation.current;
        // Each line goes to its own assistant, shown or not.
        const whose = message.assistant ?? assistantId;
        if (message.from === "assistant" && message.done)
          atWork.current.delete(whose);
        else atWork.current.add(whose);
        changeConversation(whose, (own) => ({
          ...own,
          lines: applyVoiceText(own.lines, message, number),
        }));
      }),
      // It follows the last words of the answer it is about.
      bridge.on("voice.tools_used", (message) => {
        const whose = message.assistant ?? assistantId;
        setKept((current) =>
          current.map((one) =>
            one.assistantId === whose
              ? { ...one, lines: applyToolsUsed(one.lines, message) }
              : one,
          ),
        );
      }),
      // A card of an assistant that is not shown and not at work shows here:
      // nobody left it.
      bridge.on("a2ui.card", (composed) => {
        const whose = atWork.current.has(composed.assistant)
          ? composed.assistant
          : assistantId;
        changeConversation(whose, (own) => ({
          ...own,
          cards: addCard(own.cards, composed, own.lines.length),
        }));
        // Another card folds the one before. One that holds words which are
        // not sent folds once they are gone or left.
        const inUse = (cardId: string) => cardsInUse.current.get(cardId);
        const stayLarge = new Set(
          [...cardsInUse.current.keys()].filter((cardId) =>
            inUse(cardId)?.holdsTypedWords(),
          ),
        );
        const milliseconds = largeMs.current;
        const isLarge = canShowLarge(
          composed.a2ui_messages as Record<string, unknown>[],
        );
        setLargeCards((current) => [
          ...current
            .filter(({ cardId }) => stayLarge.has(cardId))
            .map(({ cardId }) => ({
              cardId,
              milliseconds: 0,
              leftMs: { current: 0 },
            })),
          ...(isLarge
            ? [
                {
                  cardId: composed.card_id,
                  milliseconds,
                  leftMs: { current: milliseconds },
                },
              ]
            : []),
        ]);
        onCardRef.current?.(composed);
      }),
      bridge.on("a2ui.values", (values) => {
        const { card_id } = values;
        const arrivedAt = performance.now();
        const inUse = cardsInUse.current.get(card_id);
        const show = () => {
          const shown = showNewValues(values, arrivedAt);
          if (shown) {
            inUse?.takeNoPress();
            // Moving its element would end a word that is half typed.
            const move = () => {
              changeKept((one) => ({
                ...one,
                cards: moveToEnd(one.cards, card_id, one.lines.length),
              }));
              inUse?.takeNoPress();
            };
            if (inUse) inUse.whenLeft(move);
            else move();
          }
          bridge.send("a2ui.values_result", {
            update_id: values.update_id,
            shown,
          });
        };
        // A button must not get other words under a finger.
        if (inUse) inUse.whenReleased(show);
        else show();
      }),
      bridge.on("voice.state", (message) => {
        setDeviceState(message.state);
        setMuted(message.muted ?? false);
        // An answer that was cut off is never marked complete. With several at
        // work an idle does not say whose turn ended.
        if (message.state === "idle" && atWork.current.size === 1)
          atWork.current.clear();
      }),
      bridge.on("voice.closed", () => {
        atWork.current.clear();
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
      conversationEntries(
        lines,
        cards,
        ({ composed, state, refusal, newValues }) => {
          const cardId = composed.card_id;
          const large = largeCards.find((one) => one.cardId === cardId);
          return createElement(ComposedCard, {
            messages: composed.a2ui_messages as Record<string, unknown>[],
            state,
            refusal,
            readEnteredValues: () => enteredValues.current.get(cardId),
            onValuesChange: (values) =>
              enteredValues.current.set(cardId, values),
            onAnswer: (actionName, actionValues, values) => {
              atWork.current.add(composed.assistant);
              answer(composed, actionName, actionValues, values);
            },
            onAnswerAgain: () => answerAgain(cardId),
            newValues,
            large: large && {
              ...large,
              onOver: () =>
                setLargeCards((now) =>
                  now.filter((one) => one.cardId !== cardId),
                ),
            },
            onInUse: (inUse) => {
              if (inUse) cardsInUse.current.set(cardId, inUse);
              else cardsInUse.current.delete(cardId);
            },
            onSeen: (element) => {
              if (seenCards.current.has(cardId)) return;
              seenCards.current.add(cardId);
              onCardSeenRef.current?.(element);
            },
          });
        },
        { advanced, largeCardIds: largeCards.map(({ cardId }) => cardId) },
      ),
    [lines, cards, answer, answerAgain, advanced, largeCards],
  );

  const sendTyped = useCallback(
    (text: string) => {
      atWork.current.add(assistantId);
      bridge.send("voice.typed", { assistant: assistantId, text });
    },
    [bridge, assistantId],
  );

  return {
    entries,
    // What the assistant says now, for the captions of a call.
    caption: captionWords(lines, conversation.current),
    deviceState,
    muted,
    sendTyped,
  };
}
