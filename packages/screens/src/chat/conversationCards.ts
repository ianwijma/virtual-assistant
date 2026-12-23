import type { CardAnswerOutcome, ComposedCard } from "@heem/bridge";
import type { ComposedCardState } from "@heem/ui";

/** A card an assistant composed, in the thread. */
export type ConversationCard = {
  composed: ComposedCard;
  /** How many lines there were when it came: it stands after them. */
  linesBefore: number;
  state: ComposedCardState;
  /** Why its answer was not taken, in one line. */
  refusal?: string;
};

/** Adds a card after the lines that are there. The same card comes once. */
export function addCard(
  cards: ConversationCard[],
  composed: ComposedCard,
  linesBefore: number,
): ConversationCard[] {
  if (cards.some((card) => card.composed.card_id === composed.card_id)) {
    return cards;
  }
  return [...cards, { composed, linesBefore, state: "open" }];
}

const notSent = "Not sent. Try again.";

const refusals: Partial<Record<CardAnswerOutcome, string>> = {
  busy: "Too much is waiting right now. Try again.",
  too_large: "This is too much to send. Make it shorter.",
  unknown_action: "This button does not work.",
};

function change(
  cards: ConversationCard[],
  cardId: string,
  changed: Pick<ConversationCard, "state" | "refusal">,
): ConversationCard[] {
  return cards.map((card) =>
    card.composed.card_id === cardId
      ? { ...card, refusal: undefined, ...changed }
      : card,
  );
}

/** A person's answer is on its way. */
export function answerSent(
  cards: ConversationCard[],
  cardId: string,
): ConversationCard[] {
  return change(cards, cardId, { state: "waiting" });
}

/** The answer did not go, or nothing came of it: the card can be used again. */
export function answerNotSent(
  cards: ConversationCard[],
  cardId: string,
): ConversationCard[] {
  return change(cards, cardId, { state: "open", refusal: notSent });
}

/**
 * What came of an answer. A card that is answered, or that the server does not
 * know, stays switched off. Any other card can be used again.
 */
export function answerSettled(
  cards: ConversationCard[],
  cardId: string,
  outcome: CardAnswerOutcome,
): ConversationCard[] {
  const refusal = refusals[outcome];
  return change(
    cards,
    cardId,
    refusal ? { state: "open", refusal } : { state: "answered" },
  );
}

/**
 * The connection went, so no result comes for the answers on their way. Their
 * cards can be used again: an answer that did arrive is not taken twice.
 */
export function answersLost(cards: ConversationCard[]): ConversationCard[] {
  return cards.some((card) => card.state === "waiting")
    ? cards.map((card) =>
        card.state === "waiting"
          ? { ...card, state: "open", refusal: notSent }
          : card,
      )
    : cards;
}
