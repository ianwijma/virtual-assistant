/** How many cards show in full at the top right. */
export const shownCards = 3;

/** How many edges of the deck show behind the third card. */
export const shownEdges = 2;

export type StackPlace = {
  /** A whole card, an edge of the deck, or a card that is not shown. */
  kind: "card" | "edge" | "hidden";
  /** How many card steps (card height and the gap) it lies below the first. */
  steps: number;
  /** How many edge steps (12) it lies further down. */
  peeks: number;
  /** The width of the card, as a part of the full width. */
  scale: number;
  opacity: number;
};

/**
 * Where the card of a rank stands. Rank 0 is the newest. Closed, three
 * cards show; the ones behind lie as edges alone, narrower and fainter, and
 * past two edges nothing shows. Open, every card is one long list.
 */
export function stackPlace(rank: number, open: boolean): StackPlace {
  if (open || rank < shownCards) {
    return { kind: "card", steps: rank, peeks: 0, scale: 1, opacity: 1 };
  }
  const behind = shownCards - 1;
  if (rank === shownCards) {
    return {
      kind: "edge",
      steps: behind,
      peeks: 1,
      scale: 0.93,
      opacity: 0.85,
    };
  }
  if (rank === shownCards + 1) {
    return { kind: "edge", steps: behind, peeks: 2, scale: 0.86, opacity: 0.6 };
  }
  return { kind: "hidden", steps: behind, peeks: 2, scale: 0.86, opacity: 0 };
}

/** The height of the stack in card steps and edge steps (the pill is added by the stack). */
export function stackExtent(
  count: number,
  open: boolean,
): { steps: number; peeks: number } {
  if (open) return { steps: count, peeks: 0 };
  const cards = Math.min(count, shownCards);
  return {
    steps: Math.max(cards - 1, 0),
    peeks: Math.min(Math.max(count - shownCards, 0), shownEdges),
  };
}

/** The third card opens the list, when more cards wait behind it. */
export function opensTheList(count: number, rank: number, open: boolean) {
  return !open && count > shownCards && rank === shownCards - 1;
}
