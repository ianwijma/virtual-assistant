// The listening setting of the desktop: its status, the commands of
// apps/client/src-tauri/src/listening/commands.rs behind a small interface,
// an in-memory fake for a plain browser, and the key text helpers.
import { onDesktopEvent } from "./desktopEvent";
import type { ListeningDraft } from "./listeningDraft";

/**
 * The command a person binds in the desktop's own keyboard settings (decision
 * 1552). The flag is `TOGGLE_MICROPHONE_FLAG` of the desktop.
 */
export const toggleMicrophoneCommand = "heem-client --toggle-microphone";

/** What the listening page shows. Mirrors `ListeningStatus` of the desktop. */
export type ListeningStatus = {
  /** The person muted the microphone. */
  muted: boolean;
  alwaysListeningOn: boolean;
  /** Tauri global-shortcut text, such as `Control+Shift+Space`. */
  pushToTalkKeys: string[];
  /** Kept keys that the desktop did not register. */
  unregisteredKeys: string[];
  /** Key text to the key the system reports for it (Wayland), when it has one. */
  systemKeys: Record<string, string>;
  lockStateKnown: boolean;
  /**
   * The application that records from the microphone, while always listening
   * waits for it. Null when none does, empty when it has no name.
   */
  pausedBy: string | null;
  /** Whether the desktop can tell that another application records. */
  recordersKnown: boolean;
  keyChoice: "inApp" | "systemDialog";
  /** A push-to-talk key is held, or the toggle is on: the server listens. */
  talkKeyOn: boolean;
  /** The microphone should be open, and no sound comes from it. */
  microphoneMissing: boolean;
  /** There is no speaker to play on. */
  speakerMissing: boolean;
};

/** The event of `STATUS_EVENT` of the desktop. */
export const LISTENING_STATUS_EVENT = "heem-listening:status";

export interface ListeningApi {
  read(): Promise<ListeningStatus>;
  /** Mutes or unmutes the microphone at once. It is not kept over a restart. */
  setMuted(muted: boolean): Promise<void>;
  /**
   * Mutes or unmutes the open conversation only. The app tells the server, in
   * order with the mute of the microphone. Not there in a browser, where the
   * page tells the server itself.
   */
  setConversationMuted?(muted: boolean): Promise<void>;
  /** Rejects with a text. */
  setAlways(on: boolean): Promise<void>;
  /** Rejects with a text when a key does not parse. Calling it again with the same keys tries again. */
  setKeys(keys: string[]): Promise<void>;
  /**
   * Told when the status changes. `onSubscribed` is called once the
   * subscription stands, so a read after it misses no change. Returns the way
   * to stop listening.
   */
  onStatus(
    callback: (status: ListeningStatus) => void,
    onSubscribed?: () => void,
  ): () => void;
}

/** The commands of the desktop app. */
export function tauriListeningApi(): ListeningApi {
  return {
    async read() {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<ListeningStatus>("listening_setting");
    },
    async setAlways(on) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("listening_set_always", { on });
    },
    async setKeys(keys) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("listening_set_push_to_talk_keys", { keys });
    },
    async setMuted(muted) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("listening_set_muted", { muted });
    },
    async setConversationMuted(muted) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("listening_set_conversation_muted", { muted });
    },
    onStatus: (callback, onSubscribed) =>
      onDesktopEvent(LISTENING_STATUS_EVENT, callback, onSubscribed),
  };
}

/** The first start: always listening off, no key. */
export const firstStartStatus: ListeningStatus = {
  muted: false,
  alwaysListeningOn: false,
  pushToTalkKeys: [],
  unregisteredKeys: [],
  systemKeys: {},
  lockStateKnown: true,
  pausedBy: null,
  recordersKnown: true,
  keyChoice: "inApp",
  talkKeyOn: false,
  microphoneMissing: false,
  speakerMissing: false,
};

/**
 * The keys shown for a kept key: the key the system reports for it when it
 * has one (decision 1555), else the key text as a chord.
 */
export function keysShown(
  keyText: string,
  systemKeys: Record<string, string>,
): string[] {
  const system = systemKeys[keyText];
  if (system)
    return system
      .split("+")
      .map((part) => part.trim())
      .filter((part) => part !== "");
  return chordShown(keyText);
}

/** In memory, for a browser. */
export function fakeListeningApi(
  start: ListeningStatus = firstStartStatus,
): ListeningApi {
  let status = start;
  const listeners = new Set<(status: ListeningStatus) => void>();
  const change = (next: Partial<ListeningStatus>) => {
    status = { ...status, ...next };
    for (const listener of listeners) listener(status);
  };
  return {
    read: async () => status,
    setMuted: async (muted) => change({ muted }),
    setAlways: async (on) => change({ alwaysListeningOn: on }),
    setKeys: async (keys) => {
      if (keys.some((key) => !key.trim()))
        throw new Error("That key cannot be used.");
      const systemKeys = Object.fromEntries(
        Object.entries(status.systemKeys).filter(([key]) => keys.includes(key)),
      );
      change({ pushToTalkKeys: keys, unregisteredKeys: [], systemKeys });
    },
    onStatus(callback, onSubscribed) {
      listeners.add(callback);
      onSubscribed?.();
      return () => listeners.delete(callback);
    },
  };
}

const CS = "Control+Shift+Space";

/**
 * A browser preview state from `?listening=first|set|wayland|not-registered|lock-unknown|paused|muted|no-devices`.
 * `set`, as on the design page: Ctrl Shift Space is saved, and F9 and always
 * listening on are an unsaved draft.
 */
export function previewFromUrl(search: string): {
  status: ListeningStatus;
  draft?: ListeningDraft;
} {
  const which = new URLSearchParams(search).get("listening");
  const base = firstStartStatus;
  switch (which) {
    case "set":
      return {
        status: { ...base, pushToTalkKeys: [CS] },
        draft: { alwaysListeningOn: true, pushToTalkKeys: [CS, "F9"] },
      };
    case "wayland":
      return {
        status: { ...base, pushToTalkKeys: [CS], keyChoice: "systemDialog" },
      };
    case "not-registered":
      return {
        status: { ...base, pushToTalkKeys: [CS], unregisteredKeys: [CS] },
      };
    case "lock-unknown":
      return {
        status: {
          ...base,
          pushToTalkKeys: [CS],
          alwaysListeningOn: true,
          lockStateKnown: false,
        },
      };
    case "paused":
      return {
        status: {
          ...base,
          pushToTalkKeys: [CS],
          alwaysListeningOn: true,
          pausedBy: "Firefox",
        },
      };
    case "muted":
      return { status: { ...base, pushToTalkKeys: [CS], muted: true } };
    case "no-devices":
      return {
        status: {
          ...base,
          pushToTalkKeys: [CS],
          alwaysListeningOn: true,
          microphoneMissing: true,
          speakerMissing: true,
        },
      };
    default:
      return { status: base };
  }
}

// --- Key text ---------------------------------------------------------

const modifierCodes = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
  "OSLeft",
  "OSRight",
]);

export type KeyEventLike = {
  code: string;
  /** What the key types on this keyboard layout. */
  key?: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
};

/** The keys held, in the Tauri order, and the one non-modifier key if any. */
export function heldKeys(event: KeyEventLike): {
  modifiers: string[];
  key?: string;
} {
  const modifiers: string[] = [];
  if (event.ctrlKey) modifiers.push("Control");
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");
  if (event.metaKey) modifiers.push("Super");
  return {
    modifiers,
    key: modifierCodes.has(event.code) ? undefined : keyName(event),
  };
}

/**
 * The key as the desktop looks it up again. It finds a letter by what is on the
 * key, not by its place: on a French keyboard the key with A on it has the code
 * KeyQ, and must become KeyA. A layout without Latin letters keeps the code.
 */
function keyName({ code, key }: KeyEventLike): string {
  return key && /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : code;
}

/** F1 to F24: the only keys that may be used alone (decision 1554). */
export function isFunctionKey(code: string): boolean {
  const match = /^F(\d{1,2})$/.exec(code);
  return match !== null && Number(match[1]) >= 1 && Number(match[1]) <= 24;
}

/**
 * The Tauri key text of a key event, such as `Control+Shift+Space` or `F9`.
 * Null when there is no other key, or no modifier with a key that is not F1
 * to F24: it is ignored.
 */
export function keyTextOf(event: KeyEventLike): string | null {
  const { modifiers, key } = heldKeys(event);
  if (!key) return null;
  if (modifiers.length === 0 && !isFunctionKey(key)) return null;
  return [...modifiers, key].join("+");
}

const shown: Record<string, string> = {
  Control: "Ctrl",
  Shift: "⇧",
  Alt: "Alt",
  Super: "Super",
};

function showKey(part: string): string {
  if (shown[part]) return shown[part];
  const letter = /^Key([A-Z])$/.exec(part);
  if (letter) return letter[1];
  const digit = /^Digit(\d)$/.exec(part);
  if (digit) return digit[1];
  return part;
}

/** The keys of a key text as they are shown: `Control+Shift+Space` is Ctrl, ⇧, Space. */
export function chordShown(keyText: string): string[] {
  return keyText.split("+").map(showKey);
}

/**
 * Whether one key text is pressed on the way to the other: all its keys are part
 * of the other's. As `share_a_chord` of the desktop. The very same is not.
 */
export function sharesAChord(one: string, other: string): boolean {
  const [first, second] = [one.split("+"), other.split("+")];
  return (
    first.length !== second.length &&
    (first.every((part) => second.includes(part)) ||
      second.every((part) => first.includes(part)))
  );
}

/** The same keys as words for a sentence: Ctrl Shift Space. */
export function chordWords(keyText: string): string {
  return chordShown(keyText)
    .map((part) => (part === "⇧" ? "Shift" : part))
    .join(" ");
}
