/** Keeps the digits of what was typed or pasted, at most one per box. */
export function digitsOnly(text: string, length: number): string {
  return text.replace(/\D/g, "").slice(0, length);
}

/** The box that waits for the next digit, or -1 when every box is filled. */
export function waitingBox(value: string, length: number): number {
  return value.length < length ? value.length : -1;
}
