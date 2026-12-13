// How the launcher page talks to its window and to the main window. The
// desktop's commands and events (`apps/client/src-tauri/src/launcher.rs`), or
// nothing in a plain browser, where there is no window to hide.

/** What the launcher asks of the main window. */
export type LauncherCommand =
  | { command: "open_area"; area_key: string }
  | { command: "open_settings" };

export type LauncherHost = {
  /** Hide the launcher window. */
  hide(): void;
  /** Hide the launcher, bring the main window forward and give it a command. */
  handOver(command: LauncherCommand): void;
  /** The global key opened the launcher. Returns the way to stop listening. */
  onOpen(listener: () => void): () => void;
  /** The window lost the focus: the page decides whether it hides. */
  onFocusLost(listener: () => void): () => void;
  /** Give the window the size of the open view, centred. */
  setSize(size: { width: number; height: number }): void;
};

/** The narrow size of the launcher list (LAUNCHER_NARROW_SIZE in launcher.rs). */
export const launcherListSize = { width: 440, height: 500 };
/** The settings view: the "Three columns" board (C) of the settings window. */
export const launcherSettingsSize = { width: 930, height: 460 };

/** The event the desktop sends to the launcher page when the key opened it. */
const OPEN_EVENT = "launcher-open";
/** The event the main window hears when the launcher hands it a command. */
const COMMAND_EVENT = "launcher-command";
/** The event the desktop sends to the launcher page when its window lost the focus. */
const FOCUS_LOST_EVENT = "launcher-focus-lost";

/** Wait for the event module, listen, and give back the way to stop. */
function listenTo<Payload>(
  event: string,
  listener: (payload: Payload) => void,
): () => void {
  let stopped = false;
  let stop: (() => void) | undefined;
  import("@tauri-apps/api/event")
    .then(({ listen }) => listen<Payload>(event, (e) => listener(e.payload)))
    .then((unlisten) => {
      if (stopped) unlisten();
      else stop = unlisten;
    })
    .catch((error) => console.warn("launcher: could not listen", error));
  return () => {
    stopped = true;
    stop?.();
  };
}

async function invokeCommand(name: string, args?: Record<string, unknown>) {
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke(name, args);
}

export function tauriLauncherHost(): LauncherHost {
  return {
    hide() {
      invokeCommand("launcher_hide").catch((error) =>
        console.warn("launcher: could not hide", error),
      );
    },
    handOver(command) {
      invokeCommand("launcher_hand_over", { command }).catch((error) =>
        console.warn("launcher: could not hand over", error),
      );
    },
    onOpen(listener) {
      return listenTo<null>(OPEN_EVENT, listener);
    },
    onFocusLost(listener) {
      return listenTo<null>(FOCUS_LOST_EVENT, listener);
    },
    setSize({ width, height }) {
      import("@tauri-apps/api/window")
        .then(async ({ getCurrentWindow, LogicalSize }) => {
          const window = getCurrentWindow();
          await window.setSize(new LogicalSize(width, height));
          await window.center();
        })
        .catch((error) => console.warn("launcher: could not resize", error));
    },
  };
}

/** For a plain browser: hiding and handing over do nothing. */
export function memoryLauncherHost(): LauncherHost {
  return {
    hide() {},
    handOver() {},
    onOpen() {
      return () => {};
    },
    onFocusLost() {
      return () => {};
    },
    setSize() {},
  };
}

/** The main window listens for what the launcher hands over. */
export function onLauncherCommand(
  listener: (command: LauncherCommand) => void,
): () => void {
  return listenTo<LauncherCommand>(COMMAND_EVENT, listener);
}

/** The event the main window sends to the launcher when the four chips change. */
const PINNED_AREAS_EVENT = "pinned-areas-changed";

/**
 * The main window tells the launcher its four pinned areas changed. Only in
 * the desktop app; in a browser there is no launcher window to tell.
 */
export function announcePinnedAreas(keys: readonly string[]) {
  if (!("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/event")
    .then(({ emitTo }) => emitTo("launcher", PINNED_AREAS_EVENT, keys))
    .catch((error) => console.warn("launcher: could not send chips", error));
}

/** The launcher hears the main window's four pinned areas. */
export function onPinnedAreasChanged(
  listener: (keys: string[]) => void,
): () => void {
  if (!("__TAURI_INTERNALS__" in window)) return () => {};
  return listenTo<string[]>(PINNED_AREAS_EVENT, listener);
}
