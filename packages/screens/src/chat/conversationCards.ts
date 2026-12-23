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

const refusals: Partial<Record<CardAnswerOutcome, string>> = {
  busy: "Too much is waiting right now. Try again.",
  too_large: "This is too much to send. Make it shorter.",
  unknown_action: "This button does not work.",
};

/** Whether the server did not take the answer and leaves the card open. */
export function isRefusal(outcome: CardAnswerOutcome): boolean {
  return refusals[outcome] !== undefined;
}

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

/** The answer certainly did not go: the card can be used again. */
export function answerNotSent(
  cards: ConversationCard[],
  cardId: string,
): ConversationCard[] {
  return change(cards, cardId, {
    state: "open",
    refusal: "Not sent. Try again.",
  });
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
 * No result came, though the answer may have arrived: the waiting card, or
 * every waiting card, stays as it was sent and offers to send that again.
 */
export function answersUnsure(
  cards: ConversationCard[],
  cardId?: string,
): ConversationCard[] {
  return cards.map((card) =>
    card.state === "waiting" &&
    (cardId === undefined || card.composed.card_id === cardId)
      ? { ...card, state: "unsure", refusal: "No reply from home yet." }
      : card,
  );
}
