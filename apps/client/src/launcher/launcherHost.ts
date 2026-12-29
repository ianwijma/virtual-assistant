// How the launcher page talks to its window and to the main window. The
// desktop's commands and events (`apps/client/src-tauri/src/launcher.rs`), or
// nothing in a plain browser, where there is no window to hide.
import { openAssistantWindow } from "../assistantWindow/assistantWindow";
import { onWindowMessage, tellWindows } from "../windowMessages";

/**
 * The launcher has every area, as on a person's own computer: the main window is
 * then the set-up, and after it the window of the settings.
 */
export const areasInLauncher = "__HEEM_AREAS_IN_LAUNCHER__" in globalThis;

/** What a part of the app asks to open. */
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
  /** A person gave the window this size. */
  keepSize(size: { width: number; height: number }): void;
  /** The app is about to give the window this size, fitted to its screen. */
  onSizing(
    listener: (size: { width: number; height: number }) => void,
  ): () => void;
};

/** The narrow size of the launcher list (LAUNCHER_NARROW_SIZE in launcher.rs). */
export const launcherListSize = { width: 440, height: 500 };
/** The clipboard view: the list with a preview beside it (540 wide on the launcher mock-up). */
export const launcherWideSize = { width: 540, height: 500 };
/** An area, such as the lists: a column of all of them, and the open one. */
export const launcherAreaSize = { width: 760, height: 560 };

/** The event the desktop sends to the launcher page when the key opened it. */
const OPEN_EVENT = "launcher-open";
/** The event the main window hears when the launcher hands it a command. */
const COMMAND_EVENT = "launcher-command";
/** The event the desktop sends to the launcher page when its window lost the focus. */
const FOCUS_LOST_EVENT = "launcher-focus-lost";
/** The event the desktop sends before it gives the launcher window a size. */
const SIZING_EVENT = "launcher-sizing";

/**
 * Wait for the event module, listen, and give back the way to stop.
 * `onListening`: from now on nothing is missed.
 */
function listenTo<Payload>(
  event: string,
  listener: (payload: Payload) => void,
  onListening?: () => void,
): () => void {
  let stopped = false;
  let stop: (() => void) | undefined;
  import("@tauri-apps/api/event")
    .then(({ listen }) => listen<Payload>(event, (e) => listener(e.payload)))
    .then((unlisten) => {
      if (stopped) return unlisten();
      stop = unlisten;
      onListening?.();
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
      // The window can be there before this page, and lose the focus unheard.
      return listenTo<null>(FOCUS_LOST_EVENT, listener, () => {
        invokeCommand("launcher_page_listens").catch((error) =>
          console.warn("launcher: could not say that it listens", error),
        );
      });
    },
    setSize({ width, height }) {
      // The desktop resizes and centres it: a window manager may ignore a
      // plain move.
      invokeCommand("launcher_set_size", { width, height }).catch((error) =>
        console.warn("launcher: could not resize", error),
      );
    },
    keepSize({ width, height }) {
      invokeCommand("launcher_keep_size", { width, height }).catch((error) =>
        console.warn("launcher: could not keep the size", error),
      );
    },
    onSizing(listener) {
      return listenTo<{ width: number; height: number }>(
        SIZING_EVENT,
        listener,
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
    keepSize() {},
    onSizing() {
      return () => {};
    },
  };
}

/**
 * What was asked of this window. An event reaches every page that listens, so
 * each takes only what is its own: an area goes to the window that has them, the
 * settings to the main window.
 */
export function onLauncherCommand(
  own: "main" | "launcher",
  listener: (command: LauncherCommand) => void,
): () => void {
  return listenTo<LauncherCommand>(COMMAND_EVENT, (asked) => {
    const isForLauncher = asked.command === "open_area" && areasInLauncher;
    if (isForLauncher === (own === "launcher")) listener(asked);
  });
}

/** The set-up is over: the launcher opens and the main window goes away. */
export function openLauncherAfterSetUp() {
  invokeCommand("launcher_after_set_up").catch((error) =>
    console.warn("launcher: could not open after the set-up", error),
  );
}

/** The event that every window hears when the four pinned areas change. */
const PINNED_AREAS_EVENT = "pinned-areas-changed";

/**
 * This window tells the others that the four pinned areas changed: the launcher
 * shows them as chips, and the main window on its bar where that has the areas.
 * Only in the desktop app; in a browser there is no other window to tell.
 */
export function announcePinnedAreas(keys: readonly string[]) {
  if (!("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/event")
    .then(({ emit }) => emit(PINNED_AREAS_EVENT, keys))
    .catch((error) => console.warn("launcher: could not send chips", error));
}

/** This window tells the launcher which assistant it shows. */
export const announceShownAssistant = (assistantId: string) =>
  tellWindows({ kind: "assistant_shown", assistantId });

/**
 * The person picked another assistant in this window: the main window and the
 * assistant's own window show the same one.
 */
export const announcePickedAssistant = (assistantId: string) =>
  tellWindows({ kind: "assistant_picked", assistantId });

/** Hear a pick made in the other window with the assistant. */
export const onAssistantPicked = (listener: (assistantId: string) => void) =>
  onWindowMessage("assistant_picked", (picked) => listener(picked.assistantId));

/** The launcher hears which assistant the other windows show. */
export const onShownAssistantChanged = (
  listener: (assistantId: string) => void,
) => onWindowMessage("assistant_shown", (shown) => listener(shown.assistantId));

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

/** Hear the four pinned areas when a window changed them, also this one. */
export function onPinnedAreasChanged(
  listener: (keys: string[]) => void,
): () => void {
  if (!("__TAURI_INTERNALS__" in window)) return () => {};
  return listenTo<string[]>(PINNED_AREAS_EVENT, listener);
}
