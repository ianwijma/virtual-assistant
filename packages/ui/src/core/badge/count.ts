/** A number of 100 or more is shown as 99+. */
export function formatCount(count: number): string {
  return count >= 100 ? "99+" : String(Math.max(0, Math.trunc(count)));
}
