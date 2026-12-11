import { invoke } from "@tauri-apps/api/core";

/** A home server the device found on the network. */
export type FoundServer = {
  householdName: string;
  address: string;
  /** The fingerprint of the server's key, from its announcement. */
  fingerprint: string;
};

/**
 * Find the home servers on the network. In the app this asks the
 * `find_servers` command, which browses mDNS. A stand-in, for the browser run
 * and the screenshot walk in development builds only, waits a moment, then
 * finds one server. "Home" is the household name in the reference
 * `session.welcome`.
 */
export async function findServers(walk: boolean): Promise<FoundServer[]> {
  if (import.meta.env.DEV && (walk || !("__TAURI_INTERNALS__" in window))) {
    await new Promise((resolve) => setTimeout(resolve, 600));
    return [
      { householdName: "Home", address: "heem.local", fingerprint: "walk" },
    ];
  }
  try {
    return await invoke<FoundServer[]>("find_servers");
  } catch {
    return [];
  }
}
