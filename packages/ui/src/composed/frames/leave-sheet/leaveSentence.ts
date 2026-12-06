/**
 * The sentence under the question of the leave sheet. It names up to two
 * changes and counts the rest: "Wake word, Night dimming and 2 more have
 * changed."
 */
export function leaveSentence(changes: readonly string[]): string {
  if (changes.length === 0) return "";
  if (changes.length === 1) return `${changes[0]} has changed.`;
  if (changes.length === 2) {
    return `${changes[0]} and ${changes[1]} have changed.`;
  }
  const rest = changes.length - 2;
  return `${changes[0]}, ${changes[1]} and ${rest} more have changed.`;
}
