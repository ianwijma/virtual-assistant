import type { Bridge } from "@heem/bridge";
import { OutOfReachBanner } from "@heem/ui";
import type { CSSProperties, ReactNode } from "react";
import { QuietProvider, useQuiet } from "./QuietProvider";
import { useMeasuredHeight } from "./useMeasuredHeight";

function Frame({ children }: { children: ReactNode }) {
  const quiet = useQuiet();
  const [barRef, barHeight] = useMeasuredHeight();
  return (
    <div
      className="flex h-dvh w-full flex-col overflow-hidden"
      style={{ "--away-bar-h": `${barHeight}px` } as CSSProperties}
    >
      {quiet.away ? (
        <div
          ref={barRef}
          className="flex-none bg-bg pt-[var(--safe-top,0px)] text-text"
        >
          <OutOfReachBanner
            savedAt={quiet.savedAt}
            onTryAgain={quiet.tryAgain}
          />
        </div>
      ) : null}
      {/* The bar keeps clear of the system bar, so the screen under it need not. */}
      <div
        className={`relative min-h-[0] flex-1 ${quiet.away ? "[--safe-top:0px]" : ""}`}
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
  children,
}: {
  bridge: Bridge;
  /** As for `QuietProvider`. */
  onReachHome?: () => void;
  children: ReactNode;
}) {
  return (
    <QuietProvider bridge={bridge} onReachHome={onReachHome}>
      <Frame>{children}</Frame>
    </QuietProvider>
  );
}
