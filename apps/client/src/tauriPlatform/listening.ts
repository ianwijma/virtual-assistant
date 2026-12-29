import type { ListeningApi, ListeningStatus } from "@heem/app-frame/platform";
import { onDesktopEvent } from "./desktopEvent";

/** The event of `STATUS_EVENT` of the desktop. */
const LISTENING_STATUS_EVENT = "heem-listening:status";

/** The commands of apps/client/src-tauri/src/listening/commands.rs. */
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
