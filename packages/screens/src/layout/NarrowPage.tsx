import { TopDock, TopRoom } from "@heem/ui";
import type { ReactNode } from "react";

/** Where the Timeline opens at Now: under the top bar, not behind it. */
export const topBarOffset =
  "calc(var(--s-3) * 2 + var(--control-h-sm) + var(--s-4) + 2px)";

/**
 * A narrow page: the bar floats over the top and the content scrolls under
 * it, as the bar's design says. Fills the room the layout gives it.
 */
export function NarrowPage({
  bar,
  children,
}: {
  bar: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="absolute inset-[0px]">
      <div className="h-full overflow-y-auto pb-[calc(var(--s-16)+var(--s-8))]">
        <TopRoom className="px-3">{children}</TopRoom>
      </div>
      <TopDock>{bar}</TopDock>
    </div>
  );
}
