// The cards that point at a timer or a list of the household. The app draws
// them from its own copy: see `householdCard` of the card host.

import { EmptyLine } from "../../core/label/Label";
import { heemContentAttribute } from "../catalog";
import { type HouseholdCardName, useCardHost } from "./CardHost";
import { plainText, useCardAround, type ViewProps } from "./drawing";

/** One line for an id that leads nowhere, whatever the reason. */
export function CardGoneLine() {
  return <EmptyLine className="p-[0]!">This is no longer there.</EmptyLine>;
}

type HouseholdValues = { timer_id?: unknown; list_id?: unknown };

export function householdView(cardName: HouseholdCardName) {
  return function HouseholdView({ props }: ViewProps<HouseholdValues>) {
    const { householdCard: Drawn } = useCardHost();
    const { householdLocked = false } = useCardAround();
    const entryId = plainText(props.timer_id ?? props.list_id);
    return (
      // Marked, so a card that still waits does not count as drawn empty.
      <div
        className="flex w-full min-w-[0] flex-col"
        {...{ [heemContentAttribute]: "" }}
      >
        {Drawn ? (
          <Drawn
            key={entryId}
            cardName={cardName}
            entryId={entryId}
            locked={householdLocked}
          />
        ) : (
          <CardGoneLine />
        )}
      </div>
    );
  };
}
