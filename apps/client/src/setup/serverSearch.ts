import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** A home server the device found on the network. */
export type FoundServer = {
  householdName: string;
  address: string;
  /** The fingerprint of the server's key, from its announcement. */
  fingerprint: string;
};

/**
 * Watch for the home servers on the network, for as long as the caller wants.
 * In the app this starts the `discovery_start` command, which browses mDNS and
 * sends the whole list in a `discovery-servers` event whenever a server
 * appears or goes away. A stand-in, for the browser run and the screenshot
 * walk in development builds only, waits a moment, then finds one server.
 * "Home" is the household name in the reference `session.welcome`. Returns the
 * function that stops the watch.
 */
export function watchServers(
  walk: boolean,
  onServers: (servers: FoundServer[]) => void,
): () => void {
  const inTauri = "__TAURI_INTERNALS__" in window;
  if (import.meta.env.DEV && (walk || !inTauri)) {
    const timer = setTimeout(
      () =>
        onServers([
          { householdName: "Home", address: "heem.local", fingerprint: "walk" },
        ]),
      600,
    );
    return () => clearTimeout(timer);
  }
  if (!inTauri) return () => {};

  let stopped = false;
  let unlisten: (() => void) | undefined;
  listen<FoundServer[]>("discovery-servers", (event) =>
    onServers(event.payload),
  )
    .then((stop) => {
      // Stopped before listen resolved: stop at once.
      if (stopped) return stop();
      unlisten = stop;
      return invoke("discovery_start");
    })
    .catch(() => {});
  return () => {
    stopped = true;
    unlisten?.();
    unlisten = undefined;
    invoke("discovery_stop").catch(() => {});
  };
}
