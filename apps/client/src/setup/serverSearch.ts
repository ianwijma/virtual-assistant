import { invoke } from "@tauri-apps/api/core";

/** A home server the device found on the network. */
export type FoundServer = {
  householdName: string;
  address: string;
  /** The fingerprint of the server's key, when the finder knows it. */
  fingerprint?: string;
};

/**
 * Find the home servers on the network. In the app this asks the
 * `find_servers` command, which browses mDNS. In the browser development run
 * and in the screenshot walk there is no such command: a stand-in waits a
 * moment, then finds one server. "Home" is the household name in the
 * reference `session.welcome`.
 */
export async function findServers(walk: boolean): Promise<FoundServer[]> {
  if ("__TAURI_INTERNALS__" in window && !walk) {
    try {
      return await invoke<FoundServer[]>("find_servers");
    } catch {
      return [];
    }
  }
  // The stand-in for the browser run and the walk only.
  await new Promise((resolve) => setTimeout(resolve, 600));
  return [{ householdName: "Home", address: "heem.local" }];
}
