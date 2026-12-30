import { OutOfReachBanner, WaitLine } from "@heem/ui";
import { useQuiet } from "./QuietProvider";

/**
 * The wait line or the banner, for the top of a page column. Never both. The
 * wait line is drawn bare, so a `TopDock` can inset it. A notice of the app
 * comes under them.
 */
export function QuietTop({
  bannerRef,
  className,
}: {
  /** The banner's box, to measure the room it takes. */
  bannerRef?: (element: HTMLDivElement | null) => void;
  className?: string;
}) {
  const quiet = useQuiet();
  const waitLine = quiet.waitLineShown ? (
    <WaitLine className="flex-none" />
  ) : null;
  if (!quiet.bannerShown && !quiet.notice) return waitLine;
  return (
    <div
      ref={bannerRef}
      className={`flex flex-none flex-col gap-2 ${className ?? ""}`}
    >
      {quiet.bannerShown ? (
        <OutOfReachBanner
          savedAt={quiet.savedAt}
          isHomeOlder={quiet.isHomeOlder}
          onTryAgain={quiet.tryAgain}
        />
      ) : (
        waitLine
      )}
      {quiet.notice}
    </div>
  );
}
