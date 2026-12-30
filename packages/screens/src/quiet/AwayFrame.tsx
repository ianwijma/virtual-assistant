import type { Bridge } from "@heem/bridge";
import { OutOfReachBanner } from "@heem/ui";
import type { CSSProperties, ReactNode } from "react";
import {
  type IdleDarkness,
  isDarkStep,
  readableOpacity,
} from "../idle/darkness";
import { QuietProvider, useQuiet } from "./QuietProvider";
import { useMeasuredHeight } from "./useMeasuredHeight";

type FrameProps = {
  /**
   * What else there is to say in the place of the banner. The banner goes before
   * it, so there is one bar at a time.
   */
  notice?: ReactNode;
  /** The step of the dark that the notice dims with, on the idle screen. */
  noticeDarkness?: IdleDarkness;
  children: ReactNode;
};

const bar =
  "flex-none pt-[var(--safe-top,0px)] pr-[var(--safe-right,0px)] pl-[var(--safe-left,0px)] text-text";

function Frame({ notice, noticeDarkness = "day", children }: FrameProps) {
  const quiet = useQuiet();
  const [barRef, barHeight] = useMeasuredHeight();
  const isDark = isDarkStep(noticeDarkness);
  const hasBar = quiet.away || Boolean(notice);
  return (
    <div
      className="flex h-dvh w-full flex-col overflow-hidden"
      style={{ "--away-bar-h": `${barHeight}px` } as CSSProperties}
    >
      {quiet.away ? (
        <div ref={barRef} className={`${bar} bg-bg`}>
          <OutOfReachBanner
            savedAt={quiet.savedAt}
            isHomeOlder={quiet.isHomeOlder}
            onTryAgain={quiet.tryAgain}
          />
        </div>
      ) : notice ? (
        <div
          ref={barRef}
          // Black behind it, as behind the idle screen.
          className={`${bar} ${isDark ? "dark bg-[#000]" : "bg-bg"}`}
        >
          <div
            className="transition-opacity duration-slow ease-standard"
            style={{ opacity: readableOpacity[noticeDarkness] }}
          >
            {notice}
          </div>
        </div>
      ) : null}
      {/* The bar keeps clear of the system bar, so the screen under it need not. */}
      <div
        className={`relative min-h-[0] flex-1 ${hasBar ? "[--safe-top:0px]" : ""}`}
      >
        {children}
      </div>
    </div>
  );
}

/**
 * The household tablet's frame: the banner across the full top and the screen
 * in the room that is left. A full-height screen inside takes
 * `calc(100dvh - var(--away-bar-h, 0px))`. The children stay mounted when the
 * banner comes and goes.
 */
export function AwayFrame({
  bridge,
  onReachHome,
  ...frame
}: FrameProps & {
  bridge: Bridge;
  /** As for `QuietProvider`. */
  onReachHome?: () => void;
}) {
  return (
    <QuietProvider bridge={bridge} onReachHome={onReachHome}>
      <Frame {...frame} />
    </QuietProvider>
  );
}
