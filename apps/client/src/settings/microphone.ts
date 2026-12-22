// The microphone of the desktop: the inputs it lists and the one chosen, through
// the commands of apps/client/src-tauri/src/microphone.rs. An empty name is the
// system default.

export interface MicrophoneApi {
  /** The names of the inputs the system lists. */
  inputs(): Promise<string[]>;
  /** The chosen input's name; empty is the system default. */
  chosen(): Promise<string>;
  /** Rejects with a text. */
  choose(microphoneName: string): Promise<void>;
}

/** The commands of the desktop app. */
export function tauriMicrophoneApi(): MicrophoneApi {
  return {
    async inputs() {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<string[]>("microphone_inputs");
    },
    async chosen() {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<string>("microphone_chosen");
    },
    async choose(microphoneName) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("microphone_choose", { microphoneName });
    },
  };
}

/** In memory, for a browser. */
export function fakeMicrophoneApi(
  names: string[] = ["Built-in microphone", "USB headset"],
): MicrophoneApi {
  let chosen = "";
  return {
    inputs: async () => names,
    chosen: async () => chosen,
    choose: async (microphoneName) => {
      chosen = microphoneName;
    },
  };
}

/** The first option of the select: the empty value. */
export const systemDefaultLabel = "System default";

/**
 * The options of the select: the system default first, then the listed names.
 * A chosen name the system no longer lists stays as an option, so the select
 * shows what is kept (the desktop falls back to the default when it opens).
 */
export function microphoneOptions(
  listed: string[],
  chosen: string,
): { value: string; label: string }[] {
  const names =
    chosen && !listed.includes(chosen) ? [...listed, chosen] : listed;
  return [
    { value: "", label: systemDefaultLabel },
    ...names.map((name) => ({ value: name, label: name })),
  ];
}
