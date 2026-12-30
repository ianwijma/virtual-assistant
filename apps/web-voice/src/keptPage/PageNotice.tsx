import type { Bridge } from "@heem/bridge";
import { useQuietState } from "@heem/screens";
import { Banner, Button } from "@heem/ui";
import { useState, useSyncExternalStore } from "react";
import { readyNoticeAnswer } from "../browserPlatform";
import type { BrowserSound } from "../sound/browserSound";
import type { KeptPage } from "./keptPage";
import { pageNewsOf } from "./pageNews";

/**
 * What the kept page has to say: the bar for a newer one, or once that it opens
 * without home. And whether it does open without home, for the settings.
 */
export function usePageNotice(
  bridge: Bridge,
  keptPage: KeptPage,
  sound: BrowserSound,
) {
  const { isWhole, newerVersion } = useSyncExternalStore(
    keptPage.subscribe,
    keptPage.get,
  );
  const { reach, copyUpToDateAt } = useQuietState(bridge);
  const isInUse = useSyncExternalStore(sound.subscribe, sound.isInUse);
  const [isReadyTold, setIsReadyTold] = useState(
    () => readyNoticeAnswer.read() === "ok",
  );
  const [isLoading, setIsLoading] = useState(false);

  // The page and the first copy.
  const opensWithoutHome = isWhole && copyUpToDateAt !== undefined;
  const news = pageNewsOf({
    isHomeReached: reach === "home",
    newerVersion,
    isInUse,
    opensWithoutHome,
    isReadyTold,
  });

  const load = () => {
    setIsLoading(true);
    // It comes back only when the page stays: the browser asked about words that
    // are not saved.
    void keptPage.loadNewest().finally(() => setIsLoading(false));
  };
  const acknowledge = () => {
    readyNoticeAnswer.keep("ok");
    setIsReadyTold(true);
  };
  const notice =
    news === "newer_page" ? (
      <Banner
        kind="news"
        action={
          <Button
            kind="primary"
            size="small"
            waiting={isLoading}
            onClick={load}
          >
            Load
          </Button>
        }
      >
        Heem {newerVersion} is ready
      </Banner>
    ) : news === "ready" ? (
      <Banner
        kind="news"
        action={
          <Button size="small" onClick={acknowledge}>
            OK
          </Button>
        }
      >
        Heem now opens without home too.
      </Banner>
    ) : undefined;
  return { notice, opensWithoutHome };
}
