/** How far from the foot still counts as at the foot, in pixels (rounding of fractional scrolls). */
const slack = 4;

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
 * The thread's own scroll to the foot is told a moment later, and a card or a
 * picture may have grown by then: that is not the reader leaving the foot.
 */
export function stillFollows(
  followed: boolean,
  scrollTopBefore: number,
  scroll: { scrollTop: number; scrollHeight: number; clientHeight: number },
): boolean {
  if (atFoot(scroll)) return true;
  return followed && scroll.scrollTop >= scrollTopBefore;
}
