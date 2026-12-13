import type { Bridge } from "@heem/bridge";
import {
  bridgeSettingsStore,
  fakeListeningApi,
  type ListeningApi,
  type SettingsStore,
  tauriListeningApi,
} from "../settings";

export type SettingsWiring = {
  store: SettingsStore;
  listeningApi: ListeningApi;
};

/**
 * What the settings view of the launcher window needs: the store of this
 * device's settings on the launcher page's own bridge, and the listening
 * setting. The device's id comes from the welcome or the kept identity, as in
 * the main window.
 */
export function wireSettings(bridge: Bridge, inTauri: boolean): SettingsWiring {
  const deviceOwner = new Promise<{ type: "device"; device: string }>(
    (resolve) => {
      const stopWelcome = bridge.on("session.welcome", (body) => {
        if (!body.device) return;
        stopWelcome();
        stopIdentity();
        resolve({ type: "device", device: body.device });
      });
      const stopIdentity = bridge.on("device_copy.identity", (body) => {
        if (!body.device_id) return;
        stopWelcome();
        stopIdentity();
        resolve({ type: "device", device: body.device_id });
      });
    },
  );
  bridge.send("device_copy.identity_read", {});
  return {
    store: bridgeSettingsStore(bridge, deviceOwner),
    listeningApi: inTauri ? tauriListeningApi() : fakeListeningApi(),
  };
}
