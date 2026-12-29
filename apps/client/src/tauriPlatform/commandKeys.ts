import type {
  CommandKeysApi,
  CommandKeysStatus,
} from "@heem/app-frame/platform";
import { onDesktopEvent } from "./desktopEvent";

/** The commands of apps/client/src-tauri/src/command_keys. */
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
