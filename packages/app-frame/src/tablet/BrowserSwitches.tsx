import { Banner, Setting, Toggle } from "@heem/ui";
import { useState, useSyncExternalStore } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { IN_VIEW, useHearsInView } from "../settings/WebAppListeningPage";

const FULL_SCREEN = "Full screen";
const HEARS = "Hear the wake word";

const subscribeNothing = () => () => {};
const none = () => undefined;

/**
 * What a household page in a browser has more than a household tablet (decisions
 * 2748 and 2749). Both act at once and are kept in this browser only.
 */
export function BrowserSwitches() {
  const { fullScreenSwitch, webAppListening } = usePlatform();
  const isFullScreen = useSyncExternalStore(
    fullScreenSwitch?.subscribe ?? subscribeNothing,
    fullScreenSwitch?.isOn ?? none,
  );
  const hears = useHearsInView(webAppListening);
  const [isNotKept, setIsNotKept] = useState(false);
  if (isFullScreen === undefined && hears === undefined) return null;
  return (
    <div>
      {isNotKept ? (
        <Banner kind="error">Your changes were not saved. Try again.</Banner>
      ) : null}
      {isFullScreen === undefined ? null : (
        <Setting title={FULL_SCREEN}>
          <Toggle
            aria-label={FULL_SCREEN}
            checked={isFullScreen}
            onCheckedChange={fullScreenSwitch?.choose}
          />
        </Setting>
      )}
      {hears === undefined ? null : (
        <Setting title={HEARS} description={IN_VIEW}>
          <Toggle
            aria-label={HEARS}
            checked={hears}
            onCheckedChange={(isOn) => {
              setIsNotKept(false);
              webAppListening?.choose(isOn).catch(() => setIsNotKept(true));
            }}
          />
        </Setting>
      )}
    </div>
  );
}
