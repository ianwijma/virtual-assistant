// The microphone of the desktop: the inputs it lists and the one chosen, through
// the commands of apps/client/src-tauri/src/microphone.rs. An empty id is the
// system default. The id is the sound library's own, so two inputs with the
// same name differ.
import type { ListeningStatus } from "./listening";

/** The words of the phone's notification too (decision 2207). */
export const microphoneMissingWords =
  "The microphone is not available. Trying again…";
const speakerMissingWords = "The speaker is not available. Trying again…";

/** What of this computer's sound does not work now, in whole sentences. */
export function missingSound(status: ListeningStatus | null): string[] {
  return [
    ...(status?.microphoneMissing ? [microphoneMissingWords] : []),
    ...(status?.speakerMissing ? [speakerMissingWords] : []),
  ];
}

export interface MicrophoneInput {
  microphone_device_id: string;
  microphone_name: string;
}

export interface MicrophoneApi {
  /** The inputs the system lists. */
  inputs(): Promise<MicrophoneInput[]>;
  /** The chosen input; none is the system default. */
  chosen(): Promise<MicrophoneInput | null>;
  /** Rejects with a text. An empty id is the system default. */
  choose(input: MicrophoneInput): Promise<void>;
}

/** The commands of the desktop app. */
export function tauriMicrophoneApi(): MicrophoneApi {
  return {
    async inputs() {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<MicrophoneInput[]>("microphone_inputs");
    },
    async chosen() {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<MicrophoneInput | null>("microphone_chosen");
    },
    async choose(input) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("microphone_choose", {
        microphoneDeviceId: input.microphone_device_id,
        microphoneName: input.microphone_name,
      });
    },
  };
}

/** In memory, for a browser. */
export function fakeMicrophoneApi(
  names: string[] = ["Built-in microphone", "USB headset"],
): MicrophoneApi {
  const listed = names.map((name) => ({
    microphone_device_id: `fake:${name}`,
    microphone_name: name,
  }));
  let chosen: MicrophoneInput | null = null;
  return {
    inputs: async () => listed,
    chosen: async () => chosen,
    choose: async (input) => {
      chosen = input.microphone_device_id ? input : null;
    },
  };
}

/** The first option of the select: the empty value. */
export const systemDefaultLabel = "System default";

/**
 * The options of the select: the system default first, then the listed inputs
 * by id. Inputs with the same name get their position among them ("USB Audio
 * Device (2)"). A chosen input the system no longer lists stays as an option,
 * so the select shows what is kept (the desktop falls back to the default when
 * it opens).
 */
export function microphoneOptions(
  listed: MicrophoneInput[],
  chosen: MicrophoneInput | null,
): { value: string; label: string }[] {
  const inputs =
    chosen &&
    !listed.some(
      (input) => input.microphone_device_id === chosen.microphone_device_id,
    )
      ? [...listed, chosen]
      : listed;
  const seen = new Map<string, number>();
  const total = new Map<string, number>();
  for (const input of inputs) {
    total.set(
      input.microphone_name,
      (total.get(input.microphone_name) ?? 0) + 1,
    );
  }
  return [
    { value: "", label: systemDefaultLabel },
    ...inputs.map((input) => {
      const position = (seen.get(input.microphone_name) ?? 0) + 1;
      seen.set(input.microphone_name, position);
      return {
        value: input.microphone_device_id,
        label:
          (total.get(input.microphone_name) ?? 1) > 1
            ? `${input.microphone_name} (${position})`
            : input.microphone_name,
      };
    }),
  ];
}
