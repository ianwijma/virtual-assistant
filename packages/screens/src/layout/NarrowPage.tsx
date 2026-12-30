import { TopDock, TopRoom } from "@heem/ui";
import type { CSSProperties, ReactNode } from "react";
import { useQuiet } from "../quiet/QuietProvider";
import { QuietTop } from "../quiet/QuietTop";
import { useMeasuredHeight } from "../quiet/useMeasuredHeight";

/** Where the Timeline opens at Now: under the top bar, not behind it. */
export const topBarOffset =
  "calc(var(--s-3) * 2 + var(--control-h-sm) + var(--s-4) + 2px + var(--safe-top, 0px) + var(--quiet-room, 0px))";

/**
 * The room that the banner and the notice in the dock take from the content:
 * give `bannerRef` to `QuietTop` and put `style` on an element around what
 * keeps the room.
 */
export function useBannerRoom() {
  const [bannerRef, height] = useMeasuredHeight();
  const { bannerShown, notice } = useQuiet();
  const shown = bannerShown || !!notice;
  const style = {
    "--quiet-room": shown ? `calc(${height}px + var(--s-2))` : "0px",
  } as CSSProperties;
  return { bannerRef, style };
}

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
  const { bannerRef, style } = useBannerRoom();
  return (
    <div className="absolute inset-[0px]" style={style}>
      <div className="h-full overflow-y-auto pr-[var(--safe-right,0px)] pb-[calc(var(--tab-bar-room,calc(var(--s-16)_+_var(--s-8)))_+_var(--safe-bottom,0px))] pl-[var(--safe-left,0px)]">
        <TopRoom
          className="px-3"
          extra="var(--safe-top, 0px) + var(--quiet-room, 0px)"
        >
          {children}
        </TopRoom>
      </div>
      <TopDock className="pt-[calc(0.75rem+var(--safe-top,0px))]! pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)]">
        {bar}
        <QuietTop bannerRef={bannerRef} />
      </TopDock>
    </div>
  );
}
