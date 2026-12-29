import type { ResetApi } from "@heem/app-frame/platform";

/** The commands of apps/client/src-tauri/src/reset/mod.rs. */
export function tauriResetApi(): ResetApi {
  return {
    async begin(kind, options) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("reset_begin", { kind, needsAnswer: options?.needsAnswer });
    },
    async restart() {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("reset_restart");
    },
  };
}
