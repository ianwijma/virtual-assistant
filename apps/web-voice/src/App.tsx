import { PlatformProvider } from "@heem/app-frame/platform";
import { useEffect, useLayoutEffect, useSyncExternalStore } from "react";
import type { BrowserPlatform } from "./browserPlatform";
import { OpenElsewhere } from "./messages";
import { followPage, type TabPlace } from "./tabPlace";
import { WebApp, type WebAppCore } from "./WebApp";

/**
 * The web app, in the one tab of the browser that has its place. No core starts
 * in another tab.
 */
export function App({
  place,
  core,
  platform,
}: {
  place: TabPlace;
  core: WebAppCore;
  platform: BrowserPlatform;
}) {
  const where = useSyncExternalStore(place.subscribe, place.get);
  useEffect(() => followPage(place), [place]);
  // Hidden and not removed, so the core and what the page holds stay. On the
  // body: menus and pictures are drawn there, outside the page.
  const isHidden = where.at === "here" && !where.isSure;
  useLayoutEffect(() => {
    if (!isHidden) return;
    document.body.classList.add("invisible");
    return () => document.body.classList.remove("invisible");
  }, [isHidden]);

  if (where.at === "asking") return null;
  if (where.at === "elsewhere") {
    return <OpenElsewhere onUseHere={place.takeHere} />;
  }
  return (
    <PlatformProvider platform={platform}>
      <WebApp
        key={where.turn}
        turn={where.turn}
        place={place}
        core={core}
        platform={platform}
      />
    </PlatformProvider>
  );
}
