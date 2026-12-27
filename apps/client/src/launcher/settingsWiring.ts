import type { Bridge } from "@heem/bridge";
import {
  type AssistantWindowApi,
  fakeAssistantWindowApi,
  tauriAssistantWindowApi,
} from "../assistantWindow/assistantWindow";
import {
  bridgeSettingsStore,
  type CardTextApi,
  type CommandKeysApi,
  fakeCardTextApi,
  fakeCommandKeysApi,
  fakeListeningApi,
  type ListeningApi,
  personOfDevice,
  type SettingsStore,
  tauriCardTextApi,
  tauriCommandKeysApi,
  tauriListeningApi,
} from "../settings";

export type SettingsWiring = {
  /** This device, once its id is known. */
  deviceOwner: Promise<{ type: "device"; device: string }>;
  store: SettingsStore;
  listeningApi: ListeningApi;
  commandKeysApi: CommandKeysApi;
  assistantWindowApi: AssistantWindowApi;
  cardTextApi: CardTextApi;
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
  const person = personOfDevice(bridge);
  bridge.send("device_copy.identity_read", {});
  return {
    deviceOwner,
    store: bridgeSettingsStore(bridge, deviceOwner, person),
    // The fake is for a development build in a browser: a release build
    // always uses the desktop's commands.
    listeningApi:
      inTauri || !import.meta.env.DEV
        ? tauriListeningApi()
        : fakeListeningApi(),
    commandKeysApi:
      inTauri || !import.meta.env.DEV
        ? tauriCommandKeysApi()
        : fakeCommandKeysApi(),
    assistantWindowApi:
      inTauri || !import.meta.env.DEV
        ? tauriAssistantWindowApi()
        : fakeAssistantWindowApi(),
    cardTextApi:
      inTauri || !import.meta.env.DEV ? tauriCardTextApi() : fakeCardTextApi(),
  };
}
