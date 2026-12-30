import type { Bridge } from "@heem/bridge";
import { createContext, type ReactNode, useContext, useMemo } from "react";
import { countsAsWaiting, tryAgain, useQuietState } from "./quietState";

/** The quiet states as the screens draw them. */
export type Quiet = {
  /** Home cannot be reached. */
  away: boolean;
  /** Away, since home runs an older version than this app. */
  isHomeOlder: boolean;
  /** The screen draws the banner itself. */
  bannerShown: boolean;
  /** The time of the saved copy, such as "14:02". Left out when not known. */
  savedAt?: string;
  waitLineShown: boolean;
  /** The changes waiting to be sent. Left out when there are none. */
  waitingCount?: number;
  /** A marked change is about a record whose key passes the test. */
  isWaiting: (recordKeyTest: (recordKey: string) => boolean) => boolean;
  tryAgain: () => void;
  /** What the app around the screens has to say at their top. */
  notice?: ReactNode;
};

const allQuiet: Quiet = {
  away: false,
  isHomeOlder: false,
  bannerShown: false,
  waitLineShown: false,
  isWaiting: () => false,
  tryAgain: () => {},
};

const QuietContext = createContext<Quiet>(allQuiet);

/** Outside a provider all is quiet. */
export function useQuiet(): Quiet {
  return useContext(QuietContext);
}

/**
 * For what sits under a frame that draws the banner, the wait line and the
 * notice itself: the screens in it draw none of them again.
 */
export function QuietFramed({
  drawn = true,
  children,
}: {
  /** The frame draws them now. When not, the screens in it do. */
  drawn?: boolean;
  children: ReactNode;
}) {
  const quiet = useQuiet();
  const framed = useMemo(
    () =>
      drawn
        ? {
            ...quiet,
            bannerShown: false,
            waitLineShown: false,
            notice: undefined,
          }
        : quiet,
    [quiet, drawn],
  );
  return (
    <QuietContext.Provider value={framed}>{children}</QuietContext.Provider>
  );
}

/** "14:02": 24 hours, two digits each. */
function clockWords(at: number): string {
  const date = new Date(at);
  const two = (value: number) => String(value).padStart(2, "0");
  return `${two(date.getHours())}:${two(date.getMinutes())}`;
}

export function QuietProvider({
  bridge,
  bannerElsewhere = false,
  onReachHome,
  notice,
  children,
}: {
  bridge: Bridge;
  notice?: ReactNode;
  /**
   * Given while home cannot be reached in a way that the session does not tell,
   * such as a page that is too old for its server. "Try again" then calls this.
   */
  onReachHome?: () => void;
  /**
   * A frame around the screens has the banner (the household tablet): the
   * screens draw no banner and no count.
   */
  bannerElsewhere?: boolean;
  children: ReactNode;
}) {
  const {
    reach,
    isHomeOlder,
    copyUpToDateAt,
    waitingChanges,
    markedChangeIds,
    serverWaiting,
  } = useQuietState(bridge);
  const quiet = useMemo<Quiet>(() => {
    const marked = waitingChanges.filter((change) =>
      markedChangeIds.has(change.change_id),
    );
    const away = reach === "away" || onReachHome !== undefined;
    // A report is in the sync state only once the page no longer waits for it,
    // so it counts at once, also while home is reachable, as its row says.
    const isReport = (change: (typeof waitingChanges)[number]) =>
      change.event_kind.startsWith("feedback.");
    const sending =
      reach === "home" && marked.some((change) => !isReport(change));
    const counted = waitingChanges.filter(
      (change) =>
        countsAsWaiting(change) &&
        (isReport(change) || markedChangeIds.has(change.change_id)),
    ).length;
    return {
      away,
      isHomeOlder: isHomeOlder && onReachHome === undefined,
      bannerShown: away && !bannerElsewhere,
      savedAt:
        copyUpToDateAt === undefined ? undefined : clockWords(copyUpToDateAt),
      waitLineShown: !away && (sending || serverWaiting || reach === "unknown"),
      waitingCount: bannerElsewhere || counted === 0 ? undefined : counted,
      isWaiting: (recordKeyTest) =>
        marked.some(
          (change) =>
            change.record_key !== undefined && recordKeyTest(change.record_key),
        ),
      tryAgain: onReachHome ?? (() => tryAgain(bridge)),
      notice,
    };
  }, [
    bridge,
    bannerElsewhere,
    onReachHome,
    notice,
    reach,
    isHomeOlder,
    copyUpToDateAt,
    waitingChanges,
    markedChangeIds,
    serverWaiting,
  ]);
  return (
    <QuietContext.Provider value={quiet}>{children}</QuietContext.Provider>
  );
}
