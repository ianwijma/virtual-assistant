import { TopDock, TopRoom } from "@heem/ui";
import type { ReactNode } from "react";

/** Where the Timeline opens at Now: under the top bar, not behind it. */
export const topBarOffset =
  "calc(var(--s-3) * 2 + var(--control-h-sm) + var(--s-4) + 2px + var(--safe-top, 0px))";

/**
 * A narrow page: the bar floats over the top and the content scrolls under
 * it, as the bar's design says. Fills the room the layout gives it. The top,
 * bottom and sides keep clear of the system bars (`--safe-*`, 0 off the
 * phone); the background behind the page is left alone.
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
      <div className="h-full overflow-y-auto pr-[var(--safe-right,0px)] pb-[calc(var(--s-16)+var(--s-8)+var(--safe-bottom,0px))] pl-[var(--safe-left,0px)]">
        <TopRoom className="px-3" extra="var(--safe-top, 0px)">
          {children}
        </TopRoom>
      </div>
      <TopDock className="pt-[calc(0.75rem+var(--safe-top,0px))]! pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)]">
        {bar}
      </TopDock>
    </div>
  );
}
