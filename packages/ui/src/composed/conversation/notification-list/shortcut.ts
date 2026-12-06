type KeyPress = {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
  target: { tagName?: string; isContentEditable?: boolean } | null;
};

const editable = ["INPUT", "TEXTAREA", "SELECT"];

/**
 * The action of a row key: Ctrl D settles, Ctrl L snoozes. Only Ctrl alone
 * counts, and never from a control the person types in.
 */
export function rowShortcut(press: KeyPress): "settle" | "snooze" | null {
  const { target } = press;
  if (target?.isContentEditable || editable.includes(target?.tagName ?? "")) {
    return null;
  }
  if (!press.ctrlKey || press.shiftKey || press.altKey || press.metaKey) {
    return null;
  }
  const key = press.key.toLowerCase();
  if (key === "d") return "settle";
  if (key === "l") return "snooze";
  return null;
}
