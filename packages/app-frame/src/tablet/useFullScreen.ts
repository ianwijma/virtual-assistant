import { useEffect } from "react";
import { usePlatform } from "../platform/PlatformProvider";

/**
 * While `on`, the app's window is full screen. F11 switches it and Escape takes
 * it back to a window: anyone may, with no code (decision 2188). An open sheet
 * or menu takes Escape first.
 */
export function useFullScreen(on: boolean): void {
  const { fullScreen } = usePlatform();
  useEffect(() => {
    if (!on || !fullScreen) return;
    fullScreen.set(true);
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "F11" && !event.repeat) {
        event.preventDefault();
        fullScreen.toggle();
      } else if (event.key === "Escape" && !event.defaultPrevented) {
        fullScreen.set(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      fullScreen.set(false);
    };
  }, [on, fullScreen]);
}
