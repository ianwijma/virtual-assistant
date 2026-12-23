import type {
  Bridge,
  CardAnswer,
  CardAnswerOutcome,
  ComposedCard,
} from "@heem/bridge";
import type { CardValues } from "@heem/ui";
import { useCallback, useEffect, useRef } from "react";
import {
  answerNotSent,
  answerSent,
  answerSettled,
  answersUnsure,
  type ConversationCard,
} from "./conversationCards";

/**
 * How long an answer may go without a result before the person can send it
 * again. The server first finishes the turns ahead, so it is not short.
 */
const answerWaitMs = 30_000;

/** An answer that was sent, kept so that sending it again changes nothing. */
type SentAnswer = {
  answer: CardAnswer;
  /** The messages it went in that have no result yet. */
  unsettled: Set<number>;
  /** The last of those messages. */
  lastMessage?: number;
  timer?: ReturnType<typeof setTimeout>;
};

type ChangeCards = (
  change: (current: ConversationCard[]) => ConversationCard[],
) => void;

/**
 * Sends the answers of the cards and hears what came of them. The server keeps
 * the first answer it gets, so once one may have arrived the card stays as it
 * was sent: only the same answer can go again. The inputs come back only when
 * it is certain that no answer arrived.
 */
export function useCardAnswers(
  bridge: Bridge,
  changeCards: ChangeCards,
  connected: boolean,
) {
  const sentAnswers = useRef(new Map<string, SentAnswer>());

  const post = useCallback(
    (sent: SentAnswer) => {
      const cardId = sent.answer.card_id;
      clearTimeout(sent.timer);
      changeCards((current) => answerSent(current, cardId));
      const message = bridge.send("a2ui.answer", sent.answer);
      sent.unsettled.add(message);
      sent.lastMessage = message;
      sent.timer = setTimeout(
        () => changeCards((current) => answersUnsure(current, cardId)),
        answerWaitMs,
      );
    },
    [bridge, changeCards],
  );

  const settle = useCallback(
    (cardId: string, outcome: CardAnswerOutcome, message?: number) => {
      const sent = sentAnswers.current.get(cardId);
      // `busy` says nothing of an earlier send. Any other outcome is final.
      if (sent && outcome === "busy") {
        if (message === undefined) sent.unsettled.clear();
        else sent.unsettled.delete(message);
        if (sent.unsettled.size > 0) {
          // An earlier or a later send may still be taken. Only the last one
          // is what the person waits for.
          if (message !== sent.lastMessage) return;
          clearTimeout(sent.timer);
          changeCards((current) => answersUnsure(current, cardId));
          return;
        }
      }
      clearTimeout(sent?.timer);
      sentAnswers.current.delete(cardId);
      changeCards((current) => answerSettled(current, cardId, outcome));
    },
    [changeCards],
  );

  useEffect(() => {
    // The connection went: no result comes for what is on its way, though it
    // may have arrived.
    const loseResults = () => {
      for (const sent of sentAnswers.current.values()) clearTimeout(sent.timer);
      changeCards((current) => answersUnsure(current));
    };
    const stops = [
      // Also counts when the person no longer waits for it.
      bridge.on("a2ui.answer_result", ({ card_id, outcome }, envelope) =>
        settle(card_id, outcome, envelope.re),
      ),
      // The server took nothing from this device.
      bridge.on("permission.denied", (_, { re }) => {
        if (re === undefined) return;
        for (const [cardId, sent] of sentAnswers.current) {
          if (sent.unsettled.has(re)) settle(cardId, "unknown_action", re);
        }
      }),
      bridge.on("session.connect_failed", loseResults),
      bridge.on("session.welcome", loseResults),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, changeCards, settle]);

  useEffect(() => {
    const sent = sentAnswers.current;
    return () => {
      for (const answer of sent.values()) clearTimeout(answer.timer);
    };
  }, []);

  const answer = useCallback(
    (
      { card_id, assistant }: ComposedCard,
      actionName: string,
      actionValues: CardValues,
      enteredValues: CardValues,
    ) => {
      // A second press before the first is drawn sends nothing.
      if (sentAnswers.current.has(card_id)) return;
      if (!connected) {
        changeCards((current) => answerNotSent(current, card_id));
        return;
      }
      const sent: SentAnswer = {
        answer: {
          card_id,
          assistant,
          action_name: actionName,
          action_values: actionValues,
          entered_values: enteredValues,
        },
        unsettled: new Set(),
      };
      sentAnswers.current.set(card_id, sent);
      post(sent);
    },
    [changeCards, connected, post],
  );

  /** Sends exactly the same answer again. */
  const answerAgain = useCallback(
    (cardId: string) => {
      const sent = sentAnswers.current.get(cardId);
      if (sent && connected) post(sent);
    },
    [connected, post],
  );

  return { answer, answerAgain };
}
