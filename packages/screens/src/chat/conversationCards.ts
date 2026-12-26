import type { CardAnswerOutcome, ComposedCard } from "@heem/bridge";
import type { CardValues, ComposedCardState } from "@heem/ui";

/** A card an assistant composed, in the thread. */
export type ConversationCard = {
  composed: ComposedCard;
  /** How many lines there were when it came: it stands after them. */
  linesBefore: number;
  state: ComposedCardState;
  /** Why its answer was not taken, in one line. */
  refusal?: string;
  /** All of its values, once the assistant changed some. */
  newValues?: CardValues;
};

/** Values with those of `updateDataModel` messages put in their places. */
export function withNewValues(
  values: CardValues,
  messages: readonly unknown[],
): CardValues {
  let changed = structuredClone(values);
  for (const message of messages) {
    const update = (
      message as { updateDataModel?: { path?: string; value?: unknown } }
    ).updateDataModel;
    if (!update) continue;
    const steps = (update.path ?? "/").split("/").filter(Boolean);
    const last = steps.pop();
    if (last === undefined) {
      changed = update.value as CardValues;
      continue;
    }
    let place = changed as Record<string, unknown>;
    for (const step of steps) {
      if (typeof place[step] !== "object" || place[step] === null)
        place[step] = {};
      place = place[step] as Record<string, unknown>;
    }
    place[last] = update.value;
  }
  return changed;
}

/** The values a card came with. */
export function firstValuesOf(composed: ComposedCard): CardValues {
  for (const message of composed.a2ui_messages) {
    const created = (message as { createSurface?: { dataModel?: CardValues } })
      .createSurface;
    if (created?.dataModel) return created.dataModel;
  }
  return {};
}

/** The places that `updateDataModel` messages put values in. */
export function placesOf(messages: readonly unknown[]): string[] {
  return messages.map(
    (message) =>
      (message as { updateDataModel?: { path?: string } }).updateDataModel
        ?.path ?? "",
  );
}

/** Gives a card new values, in its place. */
export function giveNewValues(
  cards: ConversationCard[],
  cardId: string,
  newValues: CardValues,
): ConversationCard[] {
  return cards.map((card) =>
    card.composed.card_id === cardId
      ? { ...card, newValues, refusal: undefined }
      : card,
  );
}

/** Moves a card to the end, after the lines there. */
export function moveToEnd(
  cards: ConversationCard[],
  cardId: string,
  linesBefore: number,
): ConversationCard[] {
  const card = cards.find((one) => one.composed.card_id === cardId);
  if (!card) return cards;
  return [...cards.filter((one) => one !== card), { ...card, linesBefore }];
}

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

/** Changes one card. An answered card stays answered, whatever comes late. */
function change(
  cards: ConversationCard[],
  cardId: string,
  changed: Pick<ConversationCard, "state" | "refusal">,
): ConversationCard[] {
  return cards.map((card) =>
    card.composed.card_id === cardId && card.state !== "answered"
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
