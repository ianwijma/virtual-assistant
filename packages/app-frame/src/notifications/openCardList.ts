import type { CardShelf } from "./cardShelf";

/**
 * Opens the card list, after asking to leave what it would hide. While that
 * question waits for an answer, no card leaves.
 */
export function openCardList(
  shelf: Pick<CardShelf, "setListOpen" | "holdCards">,
  /** Returns true when the request waits for the person's answer. */
  requestLeave: (then: () => void, onDropped?: () => void) => boolean,
): void {
  const waits = requestLeave(
    () => {
      shelf.setListOpen(true);
      shelf.holdCards(false);
    },
    () => shelf.holdCards(false),
  );
  if (waits) shelf.holdCards(true);
}
