import type { Bridge } from "@heem/bridge";
import { useQuietState } from "@heem/screens";
import { Banner, Button } from "@heem/ui";
import { useState, useSyncExternalStore } from "react";
import { readyNoticeAnswer } from "../browserPlatform";
import type { BrowserSound } from "../sound/browserSound";
import type { KeptPage } from "./keptPage";

/**
 * What the kept page has to say: the bar for a newer one, and once that it opens
 * without home. The frame shows one bar at a time. And whether it does open
 * without home, for the settings.
 */
export function usePageNotices(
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

  const isHomeReached = reach === "home";
  // The page and the first copy: the time is there once that one is stored.
  const opensWithoutHome = isWhole && copyUpToDateAt !== undefined;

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
  return {
    opensWithoutHome,
    // Loading ends a call or a recording, so it comes after that.
    newerPageNotice:
      isHomeReached && newerVersion !== undefined && !isInUse ? (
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
      ) : undefined,
    readyNotice:
      isHomeReached && opensWithoutHome && !isReadyTold ? (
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
      ) : undefined,
  };
}
