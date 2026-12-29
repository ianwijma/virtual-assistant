// What the Android shell (MainActivity) adds to the page. Each is absent in a
// browser and on a computer, and is looked up when it is used.
import type { TabletComfort } from "@heem/app-frame/platform";

declare global {
  interface Window {
    HeemTapped?: {
      /** The id of the notification that was touched in the shade, once. */
      take(): string;
    };
    HeemLight?: { currentLux(): number };
    /**
     * Sets the window brightness and the media volume, each from 0 to 100.
     */
    HeemComfort?: {
      setBrightnessPercent(percent: number): void;
      setVolumePercent(percent: number): void;
    };
  }
}

/** The shell says so when a notification is touched while the page is there. */
const TAPPED_EVENT = "heem-notification-tapped";

/**
 * Calls `onTap` with the id of a notification that was touched in the phone's
 * own list: at once for the touch that started the app, and for each later one.
 */
export function watchTappedNotification(
  onTap: (notificationId: string) => void,
): () => void {
  const take = () => {
    const id = window.HeemTapped?.take();
    if (id) onTap(id);
  };
  take();
  window.addEventListener(TAPPED_EVENT, take);
  return () => window.removeEventListener(TAPPED_EVENT, take);
}

/** The light sensor. */
export const currentLux = (): number | undefined =>
  window.HeemLight?.currentLux();

export const androidComfort: TabletComfort = {
  setBrightnessPercent: (percent) =>
    window.HeemComfort?.setBrightnessPercent(percent),
  setVolumePercent: (percent) => window.HeemComfort?.setVolumePercent(percent),
};
