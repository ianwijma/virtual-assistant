import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** A home server the device found on the network. */
export type FoundServer = {
  householdName: string;
  address: string;
  /** The fingerprint of the server's key, from its announcement. */
  fingerprint: string;
  /** Whether this app can work with the server's protocol version. */
  protocolCompatible: boolean;
};

/** Whether the server can be chosen: the app works with its protocol version. */
export function canChoose(server: FoundServer): boolean {
  return server.protocolCompatible;
}

/** The first server that can be chosen, if any. */
export function firstChoosable(
  servers: FoundServer[],
): FoundServer | undefined {
  return servers.find(canChoose);
}

/**
 * The stops of all earlier watches. The app runs its commands side by side, so
 * a new search waits for them: a late stop would end the new search.
 */
let earlierStops: Promise<unknown> = Promise.resolve();

/**
 * Watch for the home servers on the network, for as long as the caller wants.
 * In the app this starts the `discovery_start` command, which browses mDNS and
 * sends the whole list in a `discovery-servers` event whenever a server
 * appears or goes away. A stand-in, for the browser run and the screenshot
 * walk in development builds only, waits a moment, then finds one server.
 * "Home" is the household name in the reference `session.welcome`. Returns the
 * function that stops the watch. `onFailed` is called when no search can run
 * (no command on this platform, or the network search could not start).
 */
export function watchServers(
  walk: boolean,
  onServers: (servers: FoundServer[]) => void,
  onFailed: () => void,
): () => void {
  const inTauri = "__TAURI_INTERNALS__" in window;
  if (import.meta.env.DEV && (walk || !inTauri)) {
    const timer = setTimeout(
      () =>
        onServers([
          {
            householdName: "Home",
            address: "heem.local",
            fingerprint: "walk",
            protocolCompatible: true,
          },
        ]),
      600,
    );
    return () => clearTimeout(timer);
  }
  if (!inTauri) {
    onFailed();
    return () => {};
  }

  let stopped = false;
  let unlisten: (() => void) | undefined;
  listen<FoundServer[]>("discovery-servers", (event) =>
    onServers(event.payload),
  )
    .then(async (stop) => {
      // Stopped before listen resolved: stop at once.
      if (stopped) return stop();
      unlisten = stop;
      await earlierStops;
      if (!stopped) await invoke("discovery_start");
    })
    .catch(() => {
      if (!stopped) onFailed();
    });
  return () => {
    stopped = true;
    unlisten?.();
    unlisten = undefined;
    const stop = invoke("discovery_stop").catch(() => {});
    earlierStops = Promise.all([earlierStops, stop]);
  };
}
