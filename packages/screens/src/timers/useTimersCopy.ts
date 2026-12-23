import type {
  Bridge,
  ClipboardSendTarget,
  ClipboardSendTargets,
  DeviceIdentity,
  DeviceTimers,
  HouseholdTimer,
} from "@heem/bridge";
import { useEffect, useState } from "react";
import { sharedCopy } from "../cards/sharedCopy";

/** The timers of the household and the devices they can ring on, from the core's copy. */
export type TimersCopy = {
  timers: HouseholdTimer[];
  /** The time now, in milliseconds. It moves on every second. */
  now: number;
  /** This device, when the core knows it. */
  deviceId: string | undefined;
  /** The person's other devices: what "Rings on" offers besides this one. */
  otherDevices: ClipboardSendTarget[];
};

/**
 * The device names of the last online answer, kept in memory for the session.
 * The device store keeps no device names, so while home cannot be reached the
 * names that were heard before are what a timer's second line can still say.
 */
const heardDevices = new Map<string, ClipboardSendTarget>();

function bodyOf<T>(envelope: { body: unknown }): T {
  return envelope.body as T;
}

function nothingRead(): TimersCopy {
  return {
    timers: [],
    now: Date.now(),
    deviceId: undefined,
    otherDevices: [...heardDevices.values()],
  };
}

/**
 * Reads the timers from the core's local copy and again whenever the core
 * says they changed. The other devices come from the clipboard's send
 * targets: the person's other active devices, which needs no list. Gives back
 * how to stop.
 */
function watchTimers(
  bridge: Bridge,
  update: (change: (copy: TimersCopy) => TimersCopy) => void,
): () => void {
  let live = true;
  const set = (read: Partial<TimersCopy>) => {
    if (live) update((copy) => ({ ...copy, ...read }));
  };
  const read = () => {
    bridge
      .request("device_copy.timers_read", {})
      .then((envelope) => {
        if (envelope.type === "device_copy.timers") {
          set({ timers: bodyOf<DeviceTimers>(envelope).timers });
        }
      })
      .catch(() => {});
  };
  read();
  set({ now: Date.now() });
  const stop = bridge.on("device_copy.timers_changed", read);
  // The numbers of the running timers count down.
  const tick = setInterval(() => set({ now: Date.now() }), 1000);
  bridge
    .request("device_copy.identity_read", {})
    .then((envelope) => {
      if (envelope.type === "device_copy.identity") {
        set({ deviceId: bodyOf<DeviceIdentity>(envelope).device_id });
      }
    })
    .catch(() => {});
  bridge
    .request("clipboard.send_targets_read", {})
    .then((envelope) => {
      if (envelope.type === "clipboard.send_targets") {
        const targets = bodyOf<ClipboardSendTargets>(envelope).send_targets;
        for (const target of targets) {
          heardDevices.set(target.device_id, target);
        }
        set({ otherDevices: targets });
      }
    })
    .catch(() => {});
  return () => {
    live = false;
    stop();
    clearInterval(tick);
  };
}

/** The timers, read for this screen. */
export function useTimersCopy(bridge: Bridge): TimersCopy {
  const [copy, setCopy] = useState(nothingRead);
  useEffect(() => watchTimers(bridge, setCopy), [bridge]);
  return copy;
}

/** The same, read once for all the cards that show it. */
export const useSharedTimersCopy = sharedCopy(nothingRead(), watchTimers);
