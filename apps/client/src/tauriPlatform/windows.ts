// The windows of the desktop app, as the main window and the areas reach them.
import type {
  Launcher,
  MainWindow,
  OtherWindows,
} from "@heem/app-frame/platform";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  announcePickedAssistant,
  announcePinnedAreas,
  announceShownAssistant,
  areasInLauncher,
  onAssistantPicked,
  onLauncherCommand,
  onPinnedAreasChanged,
  onShownAssistantChanged,
  openLauncherAfterSetUp,
  requestPinnedAreas,
} from "../launcher/launcherHost";

export const tauriMainWindow: MainWindow = {
  tellShown(isSettings) {
    invoke("main_window_shows", { settings: isSettings }).catch((error) =>
      console.warn("the window could not be named", error),
    );
  },
  close(isBusy) {
    invoke("main_window_close", { isBusy }).catch((error) =>
      console.warn("the window could not be closed", error),
    );
  },
  showAgain() {
    invoke("main_window_show_again").catch((error) =>
      console.warn("the window could not come back", error),
    );
  },
  onCloseRequested(listener) {
    const stop = getCurrentWindow().onCloseRequested((event) => {
      // This page closes it, so that nothing is lost or left half done.
      event.preventDefault();
      listener();
    });
    return () => void stop.then((stopListening) => stopListening());
  },
};

export const tauriLauncher: Launcher = {
  hasAreas: areasInLauncher,
  onCommand: (listener) => onLauncherCommand("main", listener),
  openAfterSetUp: openLauncherAfterSetUp,
};

export const tauriOtherWindows: OtherWindows = {
  announcePinnedAreas,
  requestPinnedAreas,
  onPinnedAreasChanged,
  announceShownAssistant,
  announcePickedAssistant,
  onShownAssistantChanged,
  onAssistantPicked,
};
