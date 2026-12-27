// The assistant's own window, as the pages reach it: the commands and events of
// apps/client/src-tauri/src/assistant_window behind small functions, and an
// in-memory fake of the choices for a plain browser.
import { onDesktopEvent } from "../settings/desktopEvent";

/** The three sizes. Mirrors `WindowSize` of the desktop. */
export type WindowSize = "bar" | "small" | "large";

/** What a person chooses about the window. Mirrors `AssistantWindowSettings`. */
export type AssistantWindowSettings = {
  /** What closing the window does during a conversation. */
  closing: "bar" | "goes_on" | "ends";
  wordsInBar: boolean;
  barOnTop: boolean;
  smallOnTop: boolean;
  largeOnTop: boolean;
  /** The app starts when the person logs in, in the tray. */
  startsAtLogin: boolean;
};

export const firstAssistantWindowSettings: AssistantWindowSettings = {
  closing: "bar",
  wordsInBar: false,
  barOnTop: true,
  smallOnTop: false,
  largeOnTop: false,
  startsAtLogin: true,
};

export interface AssistantWindowApi {
  read(): Promise<AssistantWindowSettings>;
  /** `startsAtLogin`: the person moved that switch. Else the desktop's choice stays. */
  save(
    settings: AssistantWindowSettings,
    startsAtLogin?: boolean,
  ): Promise<void>;
  onChange(
    callback: (settings: AssistantWindowSettings) => void,
    onSubscribed?: () => void,
  ): () => void;
}

async function invokeCommand<Answer>(
  name: string,
  args?: Record<string, unknown>,
): Promise<Answer> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<Answer>(name, args);
}

/**
 * Show the window; `asked`: the person asked for it, so it takes the keyboard.
 * Gives whether it shows: not on a locked computer.
 */
export function showWindow(size: WindowSize, asked: boolean): Promise<boolean> {
  return invokeCommand<boolean>("assistant_window_show", {
    size,
    asked,
  }).catch((error) => {
    console.warn("the assistant's window could not be shown", error);
    return false;
  });
}

/**
 * End whatever conversation is open: the talk key lets go of the microphone and
 * the server is told. Rejects in an app without a voice.
 */
export const endConversation = () => invokeCommand<void>("conversation_end");

/** Whether the main window is open. */
export const mainWindowIsOpen = () =>
  invokeCommand<boolean>("main_window_is_open");

/** A choice changed: the window that shows takes it over. */
export function arrangeWindow(size: WindowSize) {
  invokeCommand("assistant_window_arrange", { size }).catch((error) =>
    console.warn("the assistant's window could not be changed", error),
  );
}

export function hideWindow() {
  invokeCommand("assistant_window_hide").catch((error) =>
    console.warn("the assistant's window could not be hidden", error),
  );
}

/**
 * Open the window in the size that was used last, from another window. `start`
 * also starts a conversation.
 */
export function openAssistantWindow(start = false) {
  invokeCommand("assistant_window_open", { start }).catch((error) =>
    console.warn("the assistant could not be opened", error),
  );
}

/** The person asked for the window. The times are in milliseconds since 1970. */
export type OpenRequest = {
  size: WindowSize;
  askedAt: number;
  /** When the person asked to start a conversation too. */
  startAskedAt: number | null;
};

/** Hear each request, and the one that came before this page listened. */
export const onOpenRequest = (callback: (request: OpenRequest) => void) =>
  onDesktopEvent<OpenRequest>("assistant-window-open", callback, () => {
    invokeCommand<OpenRequest | null>("assistant_window_ready").then(
      (request) => {
        if (request) callback(request);
      },
      (error) => console.warn("the assistant could not be opened", error),
    );
  });

/**
 * The desktop asks to close the window, such as with Alt and F4. A page that
 * does not take the request in time hears that the desktop ended the
 * conversation and closed the window itself.
 */
export function onCloseRequest(
  callback: (by: "page" | "desktop") => void,
): () => void {
  let newest = 0;
  return onDesktopEvent<number>("assistant-window-close", (number) => {
    newest = number;
    invokeCommand<boolean>("assistant_window_close_taken", { number }).then(
      (taken) => {
        if (taken) callback("page");
        // Else a newer request took its place.
        else if (number === newest) callback("desktop");
      },
      (error) => console.warn("the window could not be closed", error),
    );
  });
}

/** Whether the assistant has a window of its own, told to the main window. */
export const assistantApart = "__HEEM_ASSISTANT_APART__" in globalThis;

/** The commands of the desktop app. */
export function tauriAssistantWindowApi(): AssistantWindowApi {
  return {
    read: () =>
      invokeCommand<AssistantWindowSettings>("assistant_window_settings"),
    save: (settings, startsAtLogin) =>
      invokeCommand("assistant_window_settings_save", {
        settings,
        startsAtLogin,
      }),
    onChange: (callback, onSubscribed) =>
      onDesktopEvent("assistant-window:settings", callback, onSubscribed),
  };
}

/** In memory, for a browser. */
export function fakeAssistantWindowApi(): AssistantWindowApi {
  let settings = firstAssistantWindowSettings;
  const listeners = new Set<(settings: AssistantWindowSettings) => void>();
  return {
    read: async () => settings,
    async save(next) {
      settings = next;
      for (const listener of listeners) listener(settings);
    },
    onChange(callback, onSubscribed) {
      listeners.add(callback);
      onSubscribed?.();
      return () => listeners.delete(callback);
    },
  };
}

/** What closing the window does, by what is on and what the person chose. */
export function afterClosing(
  size: WindowSize,
  talking: boolean,
  closing: AssistantWindowSettings["closing"],
): { ends: boolean; shows: "bar" | undefined } {
  if (!talking) return { ends: false, shows: undefined };
  // Closing the bar itself ends the conversation.
  if (size === "bar" || closing === "ends")
    return { ends: true, shows: undefined };
  return { ends: false, shows: closing === "bar" ? "bar" : undefined };
}
