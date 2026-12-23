import type { MediaRelay } from "@heem/screens";
import { invoke } from "@tauri-apps/api/core";

/**
 * The desktop's media relay (src-tauri/src/media_relay.rs). Its addresses hold
 * a key, so they are never logged. Without the app there is none, and nothing
 * can be played.
 */
export const mediaRelay: MediaRelay = {
  mediaAddress: async () => invoke<string>("media_relay_address"),
  youtubeAddress: async () => invoke<string>("media_relay_youtube_address"),
};
