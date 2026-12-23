import type { Bridge } from "@heem/bridge";
import type { HouseholdCardProps } from "@heem/ui";
import { ListEntryCard } from "./ListEntryCard";
import { TimerEntryCard } from "./TimerEntryCard";

/**
 * What an app gives the card host as `householdCard`. Call it once for a
 * bridge: a new one draws every card afresh.
 */
export function householdCards(bridge: Bridge) {
  return function HouseholdCard({
    cardName,
    entryId,
    locked,
  }: HouseholdCardProps) {
    // The component the model chose only says where to look: the card shows
    // what the entry really is.
    return cardName === "Checklist" || cardName === "Note" ? (
      <ListEntryCard bridge={bridge} listId={entryId} locked={locked} />
    ) : (
      <TimerEntryCard bridge={bridge} timerId={entryId} locked={locked} />
    );
  };
}
