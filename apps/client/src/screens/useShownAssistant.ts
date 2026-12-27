import type { Bridge } from "@heem/bridge";
import type { AssistantChoice } from "@heem/screens";
import { useCallback, useSyncExternalStore } from "react";
import {
  announcePickedAssistant,
  announceShownAssistant,
  onAssistantPicked,
  onShownAssistantChanged,
} from "../launcher/launcherHost";
import { readOwnDeviceSettings } from "./ownDeviceSettings";
import {
  readDeviceSetting,
  type SavedSetting,
  saveDeviceSetting,
} from "./usePinnedAreas";
import { type SessionFacts, useSession } from "./useSession";

const LAST_PICKED = "last_picked_assistant_id";
const STARTING = "starting_assistant_id";

export type ShownAssistant = {
  /** Absent while the device knows no assistant. */
  assistantId?: string;
  /** Absent until the server named the assistants. */
  name?: string;
};

/**
 * The assistant a device shows: the wanted one while it is on the device, else
 * the oldest one there. Before the server has listed them, the wanted one
 * stands as it is.
 */
export function shownAssistantOf(
  session: Pick<SessionFacts, "assistants" | "assistantId" | "assistantName">,
  wantedId: string | undefined,
): ShownAssistant {
  if (!session.assistants)
    return {
      assistantId: wantedId ?? session.assistantId,
      name: session.assistantName,
    };
  return (
    session.assistants.find((entry) => entry.assistantId === wantedId) ??
    session.assistants[0] ??
    {}
  );
}

type Store = {
  wantedId?: string;
  listeners: Set<() => void>;
  want: (assistantId: string) => void;
  pick: (assistantId: string) => void;
};

const stores = new WeakMap<Bridge, Store>();

function storeOf(bridge: Bridge): Store {
  const known = stores.get(bridge);
  if (known) return known;
  let saved: SavedSetting = {};
  const want = (assistantId: string) => {
    store.wantedId = assistantId;
    for (const listener of store.listeners) listener();
  };
  // The start: the assistant the setting names, else the last picked one. A
  // pick made before the read is done wins over it.
  let queue = readOwnDeviceSettings(bridge)
    .then((own) => {
      const lastPicked = readDeviceSetting(own, LAST_PICKED);
      saved = lastPicked.saved;
      const start = readDeviceSetting(own, STARTING).value ?? lastPicked.value;
      if (store.wantedId !== undefined || typeof start !== "string") return;
      want(start);
      announceShownAssistant(start);
    })
    .catch(() => {});
  const store: Store = {
    listeners: new Set(),
    want,
    pick(assistantId) {
      want(assistantId);
      announceShownAssistant(assistantId);
      announcePickedAssistant(assistantId);
      // Saves go one after the other, each on the version the one before made.
      queue = queue
        .then(() => saveDeviceSetting(bridge, saved, LAST_PICKED, assistantId))
        .catch(() => {});
    },
  };
  stores.set(bridge, store);
  // The launcher's page follows what the main window shows.
  onShownAssistantChanged(want);
  onAssistantPicked(want);
  // A person spoke to another assistant, by its wake phrase or the key: that
  // one is shown, so its answer stands under its own name. It is not a pick,
  // so it is not saved.
  bridge.on("voice.text", (message) => {
    if (message.from !== "heard" || message.assistant === undefined) return;
    if (message.assistant === store.wantedId) return;
    want(message.assistant);
    announceShownAssistant(message.assistant);
  });
  return store;
}

/**
 * The assistant this device shows and talks to, all it can choose from, and
 * the way to pick another. The pick is kept as the `last_picked_assistant_id`
 * setting of the device.
 */
export function useShownAssistant(bridge: Bridge): ShownAssistant & {
  assistants: AssistantChoice[];
  pick: (assistantId: string) => void;
} {
  const session = useSession(bridge);
  const store = storeOf(bridge);
  const wantedId = useSyncExternalStore(
    useCallback(
      (listener) => {
        store.listeners.add(listener);
        return () => {
          store.listeners.delete(listener);
        };
      },
      [store],
    ),
    () => store.wantedId,
  );
  return {
    ...shownAssistantOf(session, wantedId),
    assistants: session.assistants ?? [],
    pick: store.pick,
  };
}
