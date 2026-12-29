import type { Capabilities } from "@heem/bridge";
import { invoke } from "@tauri-apps/api/core";

/**
 * What this device can do, asked of the app itself: the registration states
 * exactly what the app states when it connects. Nothing is added here, so the
 * two cannot drift apart. Outside the app a page has a screen and typing.
 */
export async function deviceCapabilities(): Promise<Capabilities> {
  try {
    return await invoke<Capabilities>("device_capabilities");
  } catch {
    return { screen: true, text_input: true };
  }
}
