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
