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
};

/** The event the desktop sends to the launcher page when the key opened it. */
const OPEN_EVENT = "launcher-open";
/** The event the main window hears when the launcher hands it a command. */
const COMMAND_EVENT = "launcher-command";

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
  };
}

/** The main window listens for what the launcher hands over. */
export function onLauncherCommand(
  listener: (command: LauncherCommand) => void,
): () => void {
  return listenTo<LauncherCommand>(COMMAND_EVENT, listener);
}
