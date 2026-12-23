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
 * Whether the thread still follows after a scroll. A scroll up is the reader's,
 * also when nothing else tells of it: a screen reader scrolls without a wheel,
 * a touch or a key. The one exception is a scroll right after the thread itself
 * changed, since a layout that is shorter for a moment pulls the thread up.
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

/** How many frames a scroll can come after the change that caused it. */
const changeFrames = 3;

/**
 * Watches the thread for changes of what stands in it and of its size. Words
 * that change in place, such as the time left of a track, do not count: when
 * they take more room, the size tells it.
 */
export function watchChanges(
  scroller: HTMLElement,
  onResize: () => void,
): {
  /** Whether a scroll that is told now can come from a change. */
  justChanged: () => boolean;
  stop: () => void;
} {
  let framesLeft = 0;
  let frame = 0;
  const pass = () => {
    framesLeft -= 1;
    frame = framesLeft > 0 ? requestAnimationFrame(pass) : 0;
  };
  const changed = () => {
    framesLeft = changeFrames;
    if (frame === 0) frame = requestAnimationFrame(pass);
  };
  const size = () => `${scroller.scrollHeight} ${scroller.clientHeight}`;
  let lastSize = size();
  const contents = new MutationObserver((records) => {
    // The thread's own fade is no change of what stands in it.
    if (
      records.some(
        ({ type, target }) => type === "childList" || target !== scroller,
      )
    ) {
      changed();
    }
  });
  contents.observe(scroller, {
    subtree: true,
    childList: true,
    attributes: true,
  });
  const sizes =
    typeof ResizeObserver === "undefined"
      ? undefined
      : new ResizeObserver(() => {
          lastSize = size();
          changed();
          onResize();
        });
  sizes?.observe(scroller);
  if (scroller.firstElementChild) sizes?.observe(scroller.firstElementChild);
  return {
    justChanged: () => {
      // The scroll is told before the new size is.
      const sizeNow = size();
      if (sizeNow !== lastSize) changed();
      lastSize = sizeNow;
      return framesLeft > 0;
    },
    stop: () => {
      contents.disconnect();
      sizes?.disconnect();
      cancelAnimationFrame(frame);
    },
  };
}

const upKeys = new Set(["ArrowUp", "PageUp", "Home"]);

// In these the keys move the cursor or the value. A tick, a radio and a button
// leave them to the thread.
const ownKeys =
  "input:not([type=checkbox], [type=radio], [type=button], [type=submit], [type=reset]), " +
  "textarea, select, [contenteditable]";

/** True for a key press that can move the thread up. */
function movesUp(event: KeyboardEvent): boolean {
  // To an earlier control, which the browser then brings into view.
  if (event.key === "Tab") return event.shiftKey;
  const { target } = event;
  if (target instanceof HTMLElement && target.closest(ownKeys)) return false;
  return upKeys.has(event.key) || (event.key === " " && event.shiftKey);
}

/**
 * Watches what the reader does to move the thread: the wheel, a touch, the keys,
 * and a pointer held down, which drags the scrollbar or a selection. With it the
 * reader can leave the foot also while the thread keeps changing.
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
