import type { FoundServer } from "@heem/app-frame/platform";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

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
