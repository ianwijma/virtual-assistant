type KeyPress = Pick<KeyboardEvent, "key" | "ctrlKey" | "shiftKey">;

/**
 * True when the pressed keys are the Ctrl key a hint shows, such as `Ctrl D`
 * or `Ctrl ⇧ L`. Enter's own `↵` is not a Ctrl key.
 */
export function matchesCtrlHint(hint: string, press: KeyPress): boolean {
  const words = hint.split(" ");
  if (words[0] !== "Ctrl" || !press.ctrlKey) return false;
  const last = words[words.length - 1] ?? "";
  if (last === "Ctrl" || last === "⇧") return false;
  const wantsShift = words.includes("⇧");
  const isLetter =
    last.length === 1 && last.toLowerCase() !== last.toUpperCase();
  if (isLetter && wantsShift !== press.shiftKey) return false;
  return press.key.toLowerCase() === last.toLowerCase();
}
