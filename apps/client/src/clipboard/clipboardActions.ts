import {
  ArrowSquareOut,
  ArrowUp,
  Copy,
  FloppyDisk,
  PushPin,
  TextT,
  Trash,
} from "@heem/assets/icons";
import type { ClipboardItemSummary } from "@heem/bridge";
import type { PanelAction } from "@heem/ui";

/** The ids of the actions of an item, in the order the panel shows them. */
export type ClipboardActionId =
  | "copy"
  | "copy-plain"
  | "open"
  | "save"
  | "pin"
  | "send"
  | "delete";

/** A link: one word that starts with http:// or https://. */
export function isLink(plainText: string): boolean {
  const text = plainText.trim();
  return /^https?:\/\/\S+$/.test(text);
}

/**
 * The actions of an item in the design's order: Copy, Copy as plain text (text
 * and HTML only), Open, Save to a file, Pin, Send to a device and Delete. An
 * action the item cannot do is dimmed. Copy's key is Enter.
 */
export function clipboardActions(item: ClipboardItemSummary): PanelAction[] {
  const hasContent = item.content !== undefined;
  const canOpen = hasContent || isLink(item.plain_text);
  const isText = item.content_kind === "text" || item.content_kind === "html";
  return [
    { id: "copy", label: "Copy", icon: Copy, keyHint: "↵" },
    ...(isText
      ? [
          {
            id: "copy-plain",
            label: "Copy as plain text",
            icon: TextT,
            keyHint: "Ctrl ⇧ C",
          },
        ]
      : []),
    {
      id: "open",
      label: "Open",
      icon: ArrowSquareOut,
      keyHint: "Ctrl O",
      disabled: !canOpen,
    },
    {
      id: "save",
      label: "Save to a file",
      icon: FloppyDisk,
      keyHint: "Ctrl S",
      disabled: !hasContent,
    },
    {
      id: "pin",
      label: item.pinned ? "Unpin" : "Pin",
      icon: PushPin,
      keyHint: "Ctrl P",
    },
    { id: "send", label: "Send to a device", icon: ArrowUp, keyHint: "Ctrl T" },
    {
      id: "delete",
      label: "Delete",
      icon: Trash,
      keyHint: "Ctrl ⌫",
      danger: true,
    },
  ];
}

/**
 * The same actions as the action panel groups them: what every item can do,
 * what this kind can do, and Delete last.
 */
export function clipboardActionGroups(
  item: ClipboardItemSummary,
): { actions: PanelAction[] }[] {
  const actions = clipboardActions(item);
  return [
    ["copy", "pin", "save", "send"],
    ["copy-plain", "open"],
    ["delete"],
  ].map((ids) => ({
    actions: ids.flatMap((id) => actions.filter((one) => one.id === id)),
  }));
}

/**
 * The action a Ctrl key asks for, or undefined. Ctrl Shift C is copy as plain
 * text; it is answered as `copy-plain`.
 */
export function actionOfCtrlKey(press: {
  key: string;
  shiftKey: boolean;
}): ClipboardActionId | "copy-plain" | undefined {
  const key = press.key.toLowerCase();
  if (key === "c") return press.shiftKey ? "copy-plain" : "copy";
  if (press.shiftKey) return undefined;
  switch (key) {
    case "o":
      return "open";
    case "s":
      return "save";
    case "p":
      return "pin";
    case "t":
      return "send";
    case "backspace":
      return "delete";
    default:
      return undefined;
  }
}

/** "3 MB", "12 KB": how big a file or image is. */
export function sizeLabel(sizeBytes: number): string {
  if (sizeBytes >= 1_000_000) return `${(sizeBytes / 1_000_000).toFixed(1)} MB`;
  if (sizeBytes >= 1_000) return `${Math.round(sizeBytes / 1_000)} KB`;
  return `${sizeBytes} B`;
}
