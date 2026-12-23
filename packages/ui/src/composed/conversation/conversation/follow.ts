/** How far from the foot still counts as at the foot, in pixels (rounding of fractional scrolls). */
const slack = 4;

/** How long after a turn of the wheel, a key or a touch the thread may still move by it. */
const movesOnMs = 600;

/** True when the reader sits at the foot of the thread, so new words are followed. */
export function atFoot(scroll: {
  scrollTop: number;
  scrollHeight: number;
  clientHeight: number;
}): boolean {
  return scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight <= slack;
}

/**
 * Whether the thread still follows after a scroll. Only the reader moves it up.
 * The position alone does not tell: a card that grows leaves the foot below, and
 * a layout that is shorter for a moment pulls the thread up.
 */
export function stillFollows(
  followed: boolean,
  scrollTopBefore: number,
  scroll: { scrollTop: number; scrollHeight: number; clientHeight: number },
  byReader: boolean,
): boolean {
  if (atFoot(scroll)) return true;
  return followed && !(byReader && scroll.scrollTop < scrollTopBefore);
}

const upKeys = new Set(["ArrowUp", "PageUp", "Home"]);

/** True for a key press that can move the thread up. */
function movesUp(event: KeyboardEvent): boolean {
  // To an earlier control, which the browser then brings into view.
  if (event.key === "Tab") return event.shiftKey;
  const { target } = event;
  // There these keys move the cursor or the value.
  if (
    target instanceof HTMLElement &&
    target.closest("input, textarea, select, [contenteditable]")
  ) {
    return false;
  }
  return upKeys.has(event.key) || (event.key === " " && event.shiftKey);
}

/**
 * Watches what the reader does to move the thread: the wheel, a touch, the keys,
 * and a pointer held down, which drags the scrollbar or a selection.
 */
export function watchReader(scroller: HTMLElement): {
  /** Whether a scroll that is told now can be the reader's. */
  moves: () => boolean;
  stop: () => void;
} {
  const page = scroller.ownerDocument;
  let lastAt = Number.NEGATIVE_INFINITY;
  let held = false;
  const now = () => performance.now();
  const watching = new AbortController();
  const { signal } = watching;
  const passive = { signal, passive: true };
  scroller.addEventListener(
    "wheel",
    (event) => {
      if (event.deltaY < 0) lastAt = now();
    },
    passive,
  );
  scroller.addEventListener(
    "touchmove",
    () => {
      lastAt = now();
    },
    passive,
  );
  scroller.addEventListener(
    "pointerdown",
    (event) => {
      held = event.pointerType !== "touch";
      // A press on the scrollbar's track: the move comes after it.
      const { right } = scroller.getBoundingClientRect();
      const barWidth = scroller.offsetWidth - scroller.clientWidth;
      if (event.target === scroller && event.clientX >= right - barWidth) {
        lastAt = now();
      }
    },
    passive,
  );
  // The scrollbar can keep the release to itself: the next move tells it.
  page.addEventListener(
    "pointermove",
    (event) => {
      if (event.buttons === 0) held = false;
    },
    passive,
  );
  for (const release of ["pointerup", "pointercancel"] as const) {
    page.addEventListener(
      release,
      () => {
        held = false;
      },
      passive,
    );
  }
  // The keys go to the page when nothing in the thread has the focus.
  page.addEventListener(
    "keydown",
    (event) => {
      if (movesUp(event)) lastAt = now();
    },
    passive,
  );
  return {
    moves: () => held || now() - lastAt < movesOnMs,
    stop: () => watching.abort(),
  };
}
