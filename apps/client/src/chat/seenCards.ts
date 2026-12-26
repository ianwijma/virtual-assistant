type Listener = (card: HTMLElement) => void;

/** Tells the figure on the page of each card that a person can first see. */
export type SeenCards = {
  tell: Listener;
  /** Returns a function that stops it. */
  listen: (listener: Listener) => () => void;
};

export function createSeenCards(): SeenCards {
  const listeners = new Set<Listener>();
  return {
    tell: (card) => {
      for (const listener of listeners) listener(card);
    },
    listen: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

/**
 * Where a card is from the figure, as the person sees the screen: 1 is a whole
 * screen to the right, or up.
 */
export function whereFrom(figure: DOMRect, card: DOMRect) {
  const middle = (box: DOMRect) => ({
    x: box.left + box.width / 2,
    y: box.top + box.height / 2,
  });
  const from = middle(figure);
  const to = middle(card);
  return {
    right: (to.x - from.x) / Math.max(1, window.innerWidth),
    up: (from.y - to.y) / Math.max(1, window.innerHeight),
  };
}
