// What a person chooses about the assistant's own window, behind a small
// interface, and an in-memory fake of it for a plain browser.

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
