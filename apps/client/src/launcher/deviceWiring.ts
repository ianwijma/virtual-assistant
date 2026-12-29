import {
  type AppUpdateApi,
  appUpdateFromUrl,
  type CommandKeysApi,
  fakeAppUpdateApi,
  fakeCommandKeysApi,
  fakeListeningApi,
  type ListeningApi,
} from "@heem/app-frame/settings";
import type { Bridge } from "@heem/bridge";
import { tauriAppUpdateApi } from "../tauriPlatform/appUpdate";
import { tauriCommandKeysApi } from "../tauriPlatform/commandKeys";
import { tauriListeningApi } from "../tauriPlatform/listening";

export type DeviceWiring = {
  /** This device, once its id is known. */
  deviceOwner: Promise<{ type: "device"; device: string }>;
  listeningApi: ListeningApi;
  commandKeysApi: CommandKeysApi;
  appUpdateApi: AppUpdateApi;
};

/**
 * What the launcher, the cards and the assistant's window show of this computer:
 * its accent, its microphone and its keys. The device's id comes from the
 * welcome or the kept identity, as in the main window.
 */
export function wireDevice(bridge: Bridge, inTauri: boolean): DeviceWiring {
  const deviceOwner = new Promise<{ type: "device"; device: string }>(
    (resolve) => {
      const stopWelcome = bridge.on("session.welcome", (body) => {
        if (!body.device) return;
        stopWelcome();
        stopGranted();
        stopIdentity();
        resolve({ type: "device", device: body.device });
      });
      // Set-up that ends while this page is open: the grant is the one
      // message that comes with the id (the welcome before it has none).
      const stopGranted = bridge.on("signin.granted", (body) => {
        stopWelcome();
        stopGranted();
        stopIdentity();
        resolve({ type: "device", device: body.device });
      });
      const stopIdentity = bridge.on("device_copy.identity", (body) => {
        if (!body.device_id) return;
        stopWelcome();
        stopGranted();
        stopIdentity();
        resolve({ type: "device", device: body.device_id });
      });
    },
  );
  bridge.send("device_copy.identity_read", {});
  // The fakes are for a development build in a browser: a release build always
  // uses the desktop's commands. The test is written out each time, since the
  // build only leaves a fake out where it sees `DEV` itself.
  return {
    deviceOwner,
    listeningApi:
      inTauri || !import.meta.env.DEV
        ? tauriListeningApi()
        : fakeListeningApi(),
    commandKeysApi:
      inTauri || !import.meta.env.DEV
        ? tauriCommandKeysApi()
        : fakeCommandKeysApi(),
    appUpdateApi:
      inTauri || !import.meta.env.DEV
        ? tauriAppUpdateApi()
        : fakeAppUpdateApi(appUpdateFromUrl(location.search)),
  };
}
