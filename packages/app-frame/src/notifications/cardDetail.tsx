// How much a card shows. While the screen is shared it shows less, as the person
// chose in the settings. The desktop's side is `src-tauri/src/card_text`.

import { Bell } from "@heem/assets/icons";
import { Icon } from "@heem/ui";
import type { CardEntry } from "./NotificationCards";

/** Mirrors `CardDetail` of the desktop. With "nothing" no card is drawn. */
export type CardDetail = "everything" | "who" | "new_notification" | "nothing";

/** The line in place of the text. */
export const hiddenLine = "Text hidden while you share";

/**
 * The card with no more than this detail. `who` is what may still be read of
 * it: who it is from and which application.
 */
export function withDetail(
  entry: CardEntry,
  detail: CardDetail,
  who: Pick<CardEntry, "title" | "text">,
): CardEntry {
  if (detail === "everything") return entry;
  if (detail === "who") return { ...entry, ...who };
  return {
    ...entry,
    icon: <Icon icon={Bell} />,
    title: "New notification",
    text: hiddenLine,
    state: undefined,
  };
}
