// How the launcher page talks to its window and to the main window. The
// desktop's commands and events (`apps/client/src-tauri/src/launcher.rs`), or
// nothing in a plain browser, where there is no window to hide.
import { openAssistantWindow } from "../assistantWindow/assistantWindow";

/** What the launcher asks of the main window. */
export type LauncherCommand =
  | { command: "open_area"; area_key: string }
  | { command: "open_settings" };

export type LauncherHost = {
  /** Hide the launcher window. */
  hide(): void;
  /** Hide the launcher, bring the main window forward and give it a command. */
  handOver(command: LauncherCommand): void;
  /** Hide the launcher and open the assistant's own window. */
  openAssistant(): void;
  /** The global key opened the launcher. Returns the way to stop listening. */
  onOpen(listener: () => void): () => void;
  /** The window lost the focus: the page decides whether it hides. */
  onFocusLost(listener: () => void): () => void;
  /** Give the window the size of the open view, centred. */
  setSize(size: { width: number; height: number }): void;
};

/** The narrow size of the launcher list (LAUNCHER_NARROW_SIZE in launcher.rs). */
export const launcherListSize = { width: 440, height: 500 };
/** The clipboard view: the list with a preview beside it (540 wide on the launcher mock-up). */
export const launcherWideSize = { width: 540, height: 500 };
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
    openAssistant: () => openAssistantWindow(),
    onOpen(listener) {
      return listenTo<null>(OPEN_EVENT, listener);
    },
    onFocusLost(listener) {
      return listenTo<null>(FOCUS_LOST_EVENT, listener);
    },
    setSize({ width, height }) {
      // The desktop resizes and centres it: the window is not resizable by
      // hand, and a window manager may ignore a plain move.
      invokeCommand("launcher_set_size", { width, height }).catch((error) =>
        console.warn("launcher: could not resize", error),
      );
    },
  };
}

/** For a plain browser: hiding and handing over do nothing. */
export function memoryLauncherHost(): LauncherHost {
  return {
    hide() {},
    handOver() {},
    openAssistant() {},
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

/** The event the main window sends to the launcher when it shows another assistant. */
const SHOWN_ASSISTANT_EVENT = "shown-assistant-changed";

/** The main window tells the launcher which assistant it shows. */
export function announceShownAssistant(assistantId: string) {
  if (!("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/event")
    .then(({ emitTo }) =>
      emitTo("launcher", SHOWN_ASSISTANT_EVENT, assistantId),
    )
    .catch((error) =>
      console.warn("launcher: could not send the assistant", error),
    );
}

/** The event a window sends to the others when a person picks an assistant. */
const PICKED_ASSISTANT_EVENT = "picked-assistant";

/**
 * The person picked another assistant in this window: the main window and the
 * assistant's own window show the same one.
 */
export function announcePickedAssistant(assistantId: string) {
  if (!("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/event")
    .then(({ emit }) => emit(PICKED_ASSISTANT_EVENT, assistantId))
    .catch((error) =>
      console.warn("could not tell the other windows of the pick", error),
    );
}

/** Hear a pick made in any window, this one too. */
export function onAssistantPicked(
  listener: (assistantId: string) => void,
): () => void {
  if (!("__TAURI_INTERNALS__" in window)) return () => {};
  return listenTo<string>(PICKED_ASSISTANT_EVENT, listener);
}

/** The launcher hears which assistant the main window shows. */
export function onShownAssistantChanged(
  listener: (assistantId: string) => void,
): () => void {
  if (!("__TAURI_INTERNALS__" in window)) return () => {};
  if (new URLSearchParams(location.search).get("window") !== "launcher")
    return () => {};
  return listenTo<string>(SHOWN_ASSISTANT_EVENT, listener);
}

/** The events by which a main window made again asks the launcher for the four. */
const PINNED_AREAS_REQUEST_EVENT = "pinned-areas-request";
const PINNED_AREAS_REPLY_EVENT = "pinned-areas-reply";

/**
 * A main window made again asks the launcher for the four it shows, so both
 * show the same until the pinned areas setting is read. Only in the desktop
 * app; the listener is called once if the launcher answers.
 */
export function requestPinnedAreas(listener: (keys: string[]) => void) {
  if (!("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/event")
    .then(async ({ listen, emitTo }) => {
      const unlisten = await listen<string[]>(PINNED_AREAS_REPLY_EVENT, (e) => {
        unlisten();
        listener(e.payload);
      });
      await emitTo("launcher", PINNED_AREAS_REQUEST_EVENT, null);
    })
    .catch((error) => console.warn("launcher: could not ask for chips", error));
}

/** The launcher answers a main window's ask with the four it shows. */
export function onPinnedAreasRequest(
  current: () => readonly string[] | undefined,
): () => void {
  if (!("__TAURI_INTERNALS__" in window)) return () => {};
  return listenTo<null>(PINNED_AREAS_REQUEST_EVENT, () => {
    // No answer while the four are not known: defaults are not a saved value.
    const keys = current();
    if (!keys) return;
    import("@tauri-apps/api/event")
      .then(({ emitTo }) => emitTo("main", PINNED_AREAS_REPLY_EVENT, keys))
      .catch((error) => console.warn("launcher: could not send chips", error));
  });
}

/** The launcher hears the main window's four pinned areas. */
export function onPinnedAreasChanged(
  listener: (keys: string[]) => void,
): () => void {
  if (!("__TAURI_INTERNALS__" in window)) return () => {};
  return listenTo<string[]>(PINNED_AREAS_EVENT, listener);
}
