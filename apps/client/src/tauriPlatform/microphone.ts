import type { MicrophoneApi, MicrophoneInput } from "@heem/app-frame/platform";

/** The commands of apps/client/src-tauri/src/microphone.rs. */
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
