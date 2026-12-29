import type {
  ComputerComfort,
  ComputerComfortApi,
} from "../tablet/computerComfort";

/**
 * The commands of apps/client/src-tauri/src/computer_comfort. A browser has
 * none, and reads nothing.
 */
export const tauriComputerComfort: ComputerComfortApi = {
  async read() {
    if (!("__TAURI_INTERNALS__" in window)) return null;
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<ComputerComfort | null>("computer_comfort_read");
  },
  async setVolume(soundOutputName, volumePercent) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<boolean>("computer_volume_set", {
      soundOutputName,
      volumePercent,
    });
  },
  async setBrightness(brightnessPercent) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("computer_brightness_set", { brightnessPercent });
  },
};
