import type {
  Bridge,
  ComposedCard as ComposedCardMessage,
  CardValues as ComposedCardValues,
  DeviceState,
  PanelPageOffered,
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
import {
  addCard,
  answerNotSent,
  answerSent,
  answersUnsure,
  type ConversationCard,
  firstValuesOf,
  giveNewValues,
  moveToEnd,
  placesOf,
  withNewValues,
} from "./conversationCards";
import {
  type AssistantConversation,
  applyOfferedPage,
  applyToolsUsed,
  applyVoiceText,
  conversationEntries,
  conversationOf,
} from "./conversationLines";
import {
  type CardPress,
  type ConversationPeer,
  type PeerMessage,
  pressLastsMs,
} from "./conversationPeer";
import { type OpenedConversation, openedThread } from "./openedConversation";
import { type OpenPanelPage, PanelPageButton } from "./PanelPageButton";
import { useCardAnswers } from "./useCardAnswers";
import {
  intoTheOneThatGoesOn,
  type SendInto,
  type WordsReport,
} from "./useKeptConversations";
import { usePassedPresses } from "./usePassedPresses";
import { useUnsentValues } from "./useUnsentValues";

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
  /**
   * Another window shows this conversation too. One of them owns it. The same
   * object as long as the page lives.
   */
  peer?: ConversationPeer;
  /**
   * Names the sign-in of this device. With another one, or none, all of the
   * conversation before is dropped.
   */
  signIn?: string;
  /** The conversation a person opened from the list: only its lines show. */
  opened?: OpenedConversation;
  /**
   * An assistant whose conversation is not let go of while another one is shown:
   * the person goes back to it.
   */
  keepsOf?: string;
  /** Names the conversation that typed words go into. */
  sendInto?: SendInto;
  /** The same function as long as the page lives. Without it no such button. */
  onOpenPanelPage?: OpenPanelPage;
};

/** New values of a card that wait for the other window. */
type WaitingValues = {
  values: ComposedCardValues;
  arrivedAt: number;
  timer?: ReturnType<typeof setTimeout>;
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
    peer,
    signIn,
    opened,
    keepsOf,
    sendInto = intoTheOneThatGoesOn,
    onOpenPanelPage,
  }: ConversationOptions = {},
) {
  const keepsOfNow = useRef(keepsOf);
  keepsOfNow.current = keepsOf;
  const releasedThereNow = useRef<(updateId: string) => void>(() => {});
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
    () =>
      opened
        ? openedThread(opened, conversationOf(kept, opened.assistantId))
        : conversationOf(kept, assistantId),
    [kept, assistantId, opened],
  );
  const [deviceState, setDeviceState] = useState<DeviceState>("idle");
  const [muted, setMuted] = useState(false);

  // Line numbers start at 1 again in each conversation: `voice.closed` ends one.
  const conversation = useRef(0);
  // The one that goes on now, when the words that started it chose it.
  const conversationId = useRef<string>(undefined);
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
  const own = useCardAnswers(bridge, changeCards, connected);
  const unsent = useUnsentValues(bridge);
  const isMirror = peer?.role === "mirror";
  const signInNow = useRef(signIn);
  signInNow.current = signIn;
  const tellPeer = useCallback(
    (message: PeerMessage) =>
      peer?.send({ ...message, signIn: signInNow.current }),
    [peer],
  );
  const {
    pass: passPress,
    taken: pressTaken,
    drop: dropPresses,
  } = usePassedPresses();
  // The mirror answers nothing itself: the owner does, and says what came of
  // it. Until then the card waits.
  const answer: typeof own.answer = useCallback(
    (card, actionName, actionValues, entered) => {
      if (!isMirror) return own.answer(card, actionName, actionValues, entered);
      const cardId = card.card_id;
      passPress(
        cardId,
        (press) => {
          changeCards((current) => answerSent(current, cardId));
          tellPeer({
            kind: "answer",
            card,
            actionName,
            actionValues,
            enteredValues: entered,
            ...press,
          });
        },
        () => changeCards((current) => answerNotSent(current, cardId)),
      );
    },
    [own.answer, isMirror, passPress, changeCards, tellPeer],
  );
  const answerAgain = useCallback(
    (cardId: string) => {
      if (!isMirror) return own.answerAgain(cardId);
      passPress(
        cardId,
        (press) => {
          changeCards((current) => answerSent(current, cardId));
          tellPeer({ kind: "answer_again", cardId, ...press });
        },
        // The first time it may have arrived.
        () => changeCards((current) => answersUnsure(current, cardId)),
      );
    },
    [own.answerAgain, isMirror, passPress, changeCards, tellPeer],
  );
  const ownNow = useRef(own);
  ownNow.current = own;
  // The presses of the other window that the owner took.
  const takenPresses = useRef(new Set<string>());
  // The owner tells what each card became, once for each change.
  const toldStates = useRef(new Map<string, string>());
  useEffect(() => {
    if (peer?.role !== "owner") return;
    for (const { composed, state, refusal } of kept.flatMap(
      (one) => one.cards,
    )) {
      const cardId = composed.card_id;
      const now = `${state} ${refusal ?? ""}`;
      if ((toldStates.current.get(cardId) ?? "open ") === now) continue;
      toldStates.current.set(cardId, now);
      tellPeer({ kind: "card_state", cardId, state, refusal });
    }
  }, [kept, peer, tellPeer]);
  // New values that wait for the other window, by their update: the owner's
  // for a finger there, the mirror's for the owner's word.
  const waitingValues = useRef(new Map<string, WaitingValues>());
  const verdicts = useRef(new Map<string, boolean>());
  useEffect(() => {
    const waiting = waitingValues.current;
    return () => {
      for (const { timer } of waiting.values()) clearTimeout(timer);
      waiting.clear();
    };
  }, []);

  // The assistants that were given something to answer and have not finished.
  const atWork = useRef(new Set<string>());
  // The pages offered by the assistants whose answer is still to come.
  const offered = useRef(new Map<string, PanelPageOffered>());
  // The assistants that said something while another one was shown, until they
  // are shown.
  const unseen = useRef(new Set<string>());
  useEffect(() => {
    unseen.current.delete(assistantId);
  }, [assistantId]);

  // The words and cards of a sign-in that is over are dropped. The first one
  // drops nothing: what came with it stays.
  const signInBefore = useRef(signIn);
  useEffect(() => {
    const before = signInBefore.current;
    signInBefore.current = signIn;
    if (before === undefined || before === signIn) return;
    setKept([]);
    setLargeCards([]);
    dropPresses();
    for (const { timer } of waitingValues.current.values()) clearTimeout(timer);
    for (const held of [
      enteredValues,
      waitingValues,
      verdicts,
      toldStates,
      takenPresses,
      seenCards,
      offered,
      atWork,
      unseen,
    ])
      held.current.clear();
  }, [signIn, dropPresses]);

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
      if (keepsOfNow.current !== undefined) stay.add(keepsOfNow.current);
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
      if (!card) return false;
      // An answer that is on its way holds what the card shows now. And the
      // assistant was told already that values which come late are not shown.
      // The mirror shows what the owner showed in time.
      const isLate = performance.now() - arrivedAt > expires_after_ms;
      if (!isMirror && (card.state !== "open" || isLate)) return false;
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
    /** Shows new values in their card, here. False when it cannot any more. */
    const showHere = (
      values: ComposedCardValues,
      arrivedAt: number,
    ): boolean => {
      const { card_id } = values;
      const inUse = cardsInUse.current.get(card_id);
      if (!showNewValues(values, arrivedAt)) return false;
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
      return true;
    };
    /** Does it once no finger is on the card in this window. */
    const whenReleased = (cardId: string, then: () => void) => {
      const inUse = cardsInUse.current.get(cardId);
      // A button must not get other words under a finger.
      if (inUse) inUse.whenReleased(then);
      else then();
    };
    /** Shows them here and tells the server, and the other window. */
    const showAndTell = (values: ComposedCardValues, arrivedAt: number) =>
      whenReleased(values.card_id, () => {
        const shown = showHere(values, arrivedAt);
        bridge.send("a2ui.values_result", {
          update_id: values.update_id,
          shown,
        });
        tellPeer({
          kind: "values_verdict",
          updateId: values.update_id,
          shown,
        });
      });
    /** The owner: nobody holds the card in the other window any more. */
    const releasedThere = (updateId: string) => {
      const waiting = waitingValues.current.get(updateId);
      if (!waiting) return;
      clearTimeout(waiting.timer);
      waitingValues.current.delete(updateId);
      showAndTell(waiting.values, waiting.arrivedAt);
    };
    releasedThereNow.current = releasedThere;
    /** The mirror: both the values and the owner's word are there. */
    const followOwner = (updateId: string) => {
      const waiting = waitingValues.current.get(updateId);
      const shown = verdicts.current.get(updateId);
      if (!waiting || shown === undefined) return;
      waitingValues.current.delete(updateId);
      verdicts.current.delete(updateId);
      if (shown) showHere(waiting.values, waiting.arrivedAt);
    };
    const holdsCard = (cardId: string) =>
      keptNow.current.some((one) =>
        one.cards.some((own) => own.composed.card_id === cardId),
      );
    /** The owner: does what a press asks, once, and says that it took it. */
    const takePress = (
      { pressId, pressedAt }: CardPress,
      cardId: string,
      act: () => void,
    ) => {
      const isNew = !takenPresses.current.has(pressId);
      // The other window told the person already that this one was not sent.
      if (isNew && Date.now() - pressedAt > pressLastsMs) return;
      takenPresses.current.add(pressId);
      tellPeer({ kind: "press_taken", pressId });
      if (isNew) act();
      // The card waits there: it hears what this one is, changed or not.
      toldStates.current.set(cardId, "");
      changeKept((one) => ({ ...one }));
    };
    const hearPeer = (message: PeerMessage) => {
      if (message.signIn !== signInNow.current) return;
      switch (message.kind) {
        case "answer": {
          const { card, actionName, actionValues, enteredValues } = message;
          return takePress(message, card.card_id, () => {
            // A card this window never got is taken over with its answer.
            if (!holdsCard(card.card_id))
              changeConversation(card.assistant, (own) => ({
                ...own,
                cards: addCard(own.cards, card, own.lines.length),
              }));
            atWork.current.add(card.assistant);
            ownNow.current.answer(
              card,
              actionName,
              actionValues,
              enteredValues,
            );
          });
        }
        case "answer_again": {
          const { cardId } = message;
          // A page that loaded again does not know what was sent.
          if (!holdsCard(cardId)) return;
          return takePress(message, cardId, () =>
            ownNow.current.answerAgain(cardId),
          );
        }
        case "press_taken":
          return pressTaken(message.pressId);
        case "released":
          return releasedThere(message.updateId);
        case "wait_for_release":
          return whenReleased(message.cardId, () =>
            tellPeer({ kind: "released", updateId: message.updateId }),
          );
        case "values_verdict":
          verdicts.current.set(message.updateId, message.shown);
          return followOwner(message.updateId);
        case "card_state":
          return changeKept((one) => ({
            ...one,
            cards: one.cards.map((card) =>
              card.composed.card_id === message.cardId
                ? { ...card, state: message.state, refusal: message.refusal }
                : card,
            ),
          }));
      }
    };
    const stops = [
      peer?.on(hearPeer) ?? (() => {}),
      bridge.on("voice.text", (message) => {
        const number = conversation.current;
        const id = conversationId.current;
        // Each line goes to its own assistant, shown or not.
        const whose = message.assistant ?? assistantId;
        if (message.from === "assistant" && message.done)
          atWork.current.delete(whose);
        else atWork.current.add(whose);
        // A page is offered before the answer about it: the button waits until
        // the answer is complete. Words of the person start something else.
        const isAnswer = message.from === "assistant";
        const page = isAnswer && message.done && offered.current.get(whose);
        if (page || !isAnswer) offered.current.delete(whose);
        changeConversation(whose, (own) => {
          const lines = applyVoiceText(own.lines, message, number, id);
          return {
            ...own,
            lines: page ? applyOfferedPage(lines, page) : lines,
          };
        });
      }),
      bridge.on("help.page_offered", (page) => {
        offered.current.set(page.assistant, page);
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
        const { card_id, update_id } = values;
        const arrivedAt = performance.now();
        if (!peer) return showAndTell(values, arrivedAt);
        if (peer.role === "mirror") {
          waitingValues.current.set(update_id, { values, arrivedAt });
          return followOwner(update_id);
        }
        // Not under a finger in the other window either. When it does not
        // answer in time, they are too late, and the server hears so.
        waitingValues.current.set(update_id, {
          values,
          arrivedAt,
          timer: setTimeout(
            () => releasedThereNow.current(update_id),
            values.expires_after_ms + 1,
          ),
        });
        peer.isThere().then(
          (there) => {
            if (there)
              tellPeer({
                kind: "wait_for_release",
                updateId: update_id,
                cardId: card_id,
              });
            else releasedThereNow.current(update_id);
          },
          () => releasedThereNow.current(update_id),
        );
      }),
      bridge.on("voice.state", (message) => {
        setDeviceState(message.state);
        setMuted(message.muted ?? false);
        // An answer that was cut off is never marked complete. With several at
        // work an idle does not say whose turn ended.
        if (message.state === "idle" && atWork.current.size <= 1) {
          atWork.current.clear();
          // Its answer did not come: the next one is about something else.
          offered.current.clear();
        }
      }),
      bridge.on("voice.closed", () => {
        atWork.current.clear();
        offered.current.clear();
        conversation.current += 1;
        conversationId.current = undefined;
        setDeviceState("idle");
        setMuted(false);
      }),
      bridge.on("conversations.entered", (body) => {
        conversationId.current = body.conversation_id;
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, assistantId, peer, isMirror, tellPeer, pressTaken]);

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
            onValuesChange: (values) => {
              enteredValues.current.set(cardId, values);
              if (state === "open") unsent.changed(composed, values);
            },
            onAnswer: (actionName, actionValues, values) => {
              // The answer holds it all.
              unsent.drop(cardId);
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
        {
          advanced,
          largeCardIds: largeCards.map(({ cardId }) => cardId),
          drawOfferedPage:
            onOpenPanelPage &&
            ((page) =>
              createElement(PanelPageButton, {
                pageName: page.page_name,
                pageAddress: page.page_address,
                onOpen: onOpenPanelPage,
              })),
        },
      ),
    [
      lines,
      cards,
      answer,
      answerAgain,
      advanced,
      largeCards,
      unsent.changed,
      unsent.drop,
      onOpenPanelPage,
    ],
  );

  const sendTyped = useCallback(
    (text: string, report?: WordsReport) =>
      sendInto(({ assistant = assistantId, conversation: chosen }) => {
        atWork.current.add(assistant);
        unsent.tellNow();
        const id = bridge.send("voice.typed", {
          assistant,
          text,
          ...(chosen && { conversation: chosen }),
        });
        report?.onSent(id);
        return id;
      }, report?.notSent),
    [bridge, assistantId, sendInto, unsent.tellNow],
  );

  return { entries, deviceState, muted, sendTyped };
}
