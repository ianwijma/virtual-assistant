// The global keys of the commands (open the launcher, mute the microphone):
// the commands of apps/client/src-tauri/src/command_keys behind a small
// interface, and an in-memory fake for a plain browser.
import { onDesktopEvent } from "./desktopEvent";
import { chordShown, chordWords, keysShown, sharesAChord } from "./listening";

/** A command that can have a global key. Mirrors `KeyCommand` of the desktop. */
export type CommandName = "open_launcher" | "toggle_mute";

/** A command with its key. Mirrors `CommandShortcut` of the desktop. */
export type CommandShortcut = {
  commandName: CommandName;
  /** Tauri global-shortcut text, such as `Control+Space`. */
  key: string | null;
  /** Whether the desktop took the key. It works only when `registered`. */
  registration: "waiting" | "registered" | "refused";
  /** The key the system reports for it (Wayland), when it says one. */
  systemKey: string | null;
};

/** What the "Shortcuts" page shows. */
export type CommandKeysStatus = {
  shortcuts: CommandShortcut[];
  keyChoice: "inApp" | "systemDialog";
  /** Whether this computer has a microphone to mute. */
  canMute: boolean;
};

/** The new key of each command that changes; null removes it. */
export type KeyChanges = Partial<Record<CommandName, string | null>>;

export interface CommandKeysApi {
  read(): Promise<CommandKeysStatus>;
  /** Rejects with a text. With no changes it tries the registration again. */
  setKeys(changes: KeyChanges): Promise<void>;
  onStatus(
    callback: (status: CommandKeysStatus) => void,
    onSubscribed?: () => void,
  ): () => void;
}

/**
 * The commands a person can bind in the desktop's own keyboard settings. The
 * flags are `OPEN_LAUNCHER_FLAG` and `TOGGLE_MUTE_FLAG` of the desktop.
 */
export const commandLines: Record<CommandName, string> = {
  open_launcher: "heem-client --open-launcher",
  toggle_mute: "heem-client --toggle-mute",
};

/** The commands of the desktop app. */
export function tauriCommandKeysApi(): CommandKeysApi {
  return {
    async read() {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<CommandKeysStatus>("command_keys");
    },
    async setKeys(changes) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("command_keys_set", { changedKeys: changes });
    },
    onStatus: (callback, onSubscribed) =>
      onDesktopEvent("heem-command-keys:status", callback, onSubscribed),
  };
}

/** The first start: Ctrl+Space opens the launcher, and mute has no key. */
export const firstCommandKeys: CommandKeysStatus = {
  shortcuts: [
    {
      commandName: "open_launcher",
      key: "Control+Space",
      registration: "registered",
      systemKey: null,
    },
    {
      commandName: "toggle_mute",
      key: null,
      registration: "waiting",
      systemKey: null,
    },
  ],
  keyChoice: "inApp",
  canMute: true,
};

/** In memory, for a browser. */
export function fakeCommandKeysApi(
  start: CommandKeysStatus = firstCommandKeys,
): CommandKeysApi {
  let status = start;
  const listeners = new Set<(status: CommandKeysStatus) => void>();
  return {
    read: async () => status,
    async setKeys(changes) {
      status = {
        ...status,
        shortcuts: status.shortcuts.map((shortcut) => {
          const key = changes[shortcut.commandName];
          return {
            ...shortcut,
            key: key === undefined ? shortcut.key : key,
            registration: "registered",
            systemKey: key === undefined ? shortcut.systemKey : null,
          };
        }),
      };
      for (const listener of listeners) listener(status);
    },
    onStatus(callback, onSubscribed) {
      listeners.add(callback);
      onSubscribed?.();
      return () => listeners.delete(callback);
    },
  };
}

/** A browser preview state from `?shortcuts=set|not-registered|wayland`. */
export function commandKeysFromUrl(search: string): CommandKeysStatus {
  const which = new URLSearchParams(search).get("shortcuts");
  const launcher = firstCommandKeys.shortcuts[0];
  const mute = firstCommandKeys.shortcuts[1];
  const withMute: CommandShortcut = {
    ...mute,
    key: "Control+Alt+KeyM",
    registration: "registered",
  };
  switch (which) {
    case "set":
      return { ...firstCommandKeys, shortcuts: [launcher, withMute] };
    case "not-registered":
      return {
        ...firstCommandKeys,
        shortcuts: [{ ...launcher, registration: "refused" }, withMute],
      };
    case "wayland":
      return { ...firstCommandKeys, keyChoice: "systemDialog" };
    default:
      return firstCommandKeys;
  }
}

/** The keys of a command as they are shown, or none when no key works. */
export function workingKeys(
  status: CommandKeysStatus | null,
  commandName: CommandName,
): string[] | undefined {
  const shortcut = status?.shortcuts.find(
    (entry) => entry.commandName === commandName,
  );
  if (!shortcut?.key || shortcut.registration !== "registered")
    return undefined;
  return shortcut.systemKey
    ? keysShown(shortcut.key, { [shortcut.key]: shortcut.systemKey })
    : chordShown(shortcut.key);
}

/** A key set back to its saved value leaves the draft. */
export function normaliseKeys(
  draft: KeyChanges,
  saved: CommandKeysStatus,
): KeyChanges {
  const next: KeyChanges = {};
  for (const { commandName, key } of saved.shortcuts) {
    const drafted = draft[commandName];
    if (drafted !== undefined && drafted !== key) next[commandName] = drafted;
  }
  return next;
}

/** The key of each command with the draft over it. */
export function shownKeys(
  saved: CommandKeysStatus,
  draft: KeyChanges,
): CommandShortcut[] {
  return saved.shortcuts.map((shortcut) => {
    const drafted = draft[shortcut.commandName];
    return drafted === undefined
      ? shortcut
      : {
          ...shortcut,
          key: drafted,
          registration: "waiting",
          systemKey: null,
        };
  });
}

const usedFor: Record<CommandName, string> = {
  open_launcher: "opens the launcher",
  toggle_mute: "mutes the microphone",
};

/** Why the command cannot have this key, as a sentence, when it cannot. */
export function keyRefusal(
  key: string,
  commandName: CommandName,
  shown: CommandShortcut[],
  pushToTalkKeys: string[],
): string | undefined {
  const words = chordWords(key);
  if (pushToTalkKeys.includes(key))
    return `${words} is a push-to-talk key already. Choose another key.`;
  const other = shown.find(
    (shortcut) => shortcut.commandName !== commandName && shortcut.key === key,
  );
  if (other)
    return `${words} ${usedFor[other.commandName]} already. Choose another key.`;
  const talkKey =
    commandName === "toggle_mute" &&
    pushToTalkKeys.find((entry) => sharesAChord(entry, key));
  return talkKey ? sharedChordWords(key, talkKey) : undefined;
}

/**
 * Why a mute key and a push-to-talk key cannot be part of each other: one held
 * chord could unmute and then talk.
 */
export function sharedChordWords(key: string, other: string): string {
  return `${chordWords(key)} and ${chordWords(other)} are part of each other, so talking could unmute. Choose another key.`;
}
