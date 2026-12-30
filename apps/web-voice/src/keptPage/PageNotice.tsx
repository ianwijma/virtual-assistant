import type { PageLeave } from "@heem/app-frame";
import type { Bridge } from "@heem/bridge";
import { useQuietState } from "@heem/screens";
import { Banner, Button } from "@heem/ui";
import { type RefObject, useState, useSyncExternalStore } from "react";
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
  pageLeave: RefObject<PageLeave | null>,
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

  // A call may start, or somebody may type, while the newer page still comes in.
  const mayLoad = () => !sound.isInUse() && !pageLeave.current?.holdsInput();
  const load = async () => {
    setIsLoading(true);
    // What was just discarded is gone once the page is drawn without it.
    await new Promise((resolve) => setTimeout(resolve));
    // It comes back only when the page stays.
    await keptPage.loadNewest({ mayLoad });
    setIsLoading(false);
  };
  // Nothing takes over before the answer: after it the files of this page are gone.
  const askAndLoad = () => {
    if (!isLoading) pageLeave.current?.askFirst(() => void load());
  };
  const acknowledge = () => {
    readyNoticeAnswer.keep("ok");
    setIsReadyTold(true);
  };
  return {
    askAndLoad,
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
              onClick={askAndLoad}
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
