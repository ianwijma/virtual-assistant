import type { Window } from "@tauri-apps/api/window";
import { useEffect } from "react";

/** Act on the app's window; a failure is only logged. */
function withWindow(act: (current: Window) => Promise<unknown>): void {
  import("@tauri-apps/api/window")
    .then(({ getCurrentWindow }) => act(getCurrentWindow()))
    .catch((error) => console.warn("full screen: could not change", error));
}

/**
 * While `on`, the app's window is full screen. F11 switches it and Escape takes
 * it back to a window: anyone may, with no code (decision 2188). An open sheet
 * or menu takes Escape first.
 */
export function useFullScreen(on: boolean): void {
  useEffect(() => {
    if (!on || !("__TAURI_INTERNALS__" in window)) return;
    withWindow((current) => current.setFullscreen(true));
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "F11" && !event.repeat) {
        event.preventDefault();
        withWindow(async (current) =>
          current.setFullscreen(!(await current.isFullscreen())),
        );
      } else if (event.key === "Escape" && !event.defaultPrevented) {
        withWindow((current) => current.setFullscreen(false));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      withWindow((current) => current.setFullscreen(false));
    };
  }, [on]);
}
