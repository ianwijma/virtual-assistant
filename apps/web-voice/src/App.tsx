import { PlatformProvider } from "@heem/app-frame/platform";
import { useEffect, useSyncExternalStore } from "react";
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

  if (where.at === "asking") return null;
  if (where.at === "elsewhere") {
    return <OpenElsewhere onUseHere={place.takeHere} />;
  }
  return (
    // Hidden and not removed, so the core and what the page holds stay.
    <div className={where.isSure ? undefined : "invisible"}>
      <PlatformProvider platform={platform}>
        <WebApp
          key={where.turn}
          turn={where.turn}
          place={place}
          core={core}
          platform={platform}
        />
      </PlatformProvider>
    </div>
  );
}
