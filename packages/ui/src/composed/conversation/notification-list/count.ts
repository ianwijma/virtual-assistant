/** The words of the chip that counts what needs the person; none when nothing does. */
export function needYouLabel(count: number): string | null {
  if (count <= 0) return null;
  return count === 1 ? "1 needs you" : `${count} need you`;
}
