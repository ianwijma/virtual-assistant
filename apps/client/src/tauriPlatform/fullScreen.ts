import type { Window } from "@tauri-apps/api/window";
import type { FullScreen } from "../platform/platform";

/** Act on the app's window; a failure is only logged. */
function withWindow(act: (current: Window) => Promise<unknown>): void {
  import("@tauri-apps/api/window")
    .then(({ getCurrentWindow }) => act(getCurrentWindow()))
    .catch((error) => console.warn("full screen: could not change", error));
}

export const tauriFullScreen: FullScreen = {
  set: (on) => withWindow((current) => current.setFullscreen(on)),
  toggle: () =>
    withWindow(async (current) =>
      current.setFullscreen(!(await current.isFullscreen())),
    ),
};
