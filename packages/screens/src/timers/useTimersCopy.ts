import type {
  Bridge,
  ClipboardSendTarget,
  ClipboardSendTargets,
  DeviceIdentity,
  DeviceTimers,
  HouseholdTimer,
} from "@heem/bridge";
import { useEffect, useState } from "react";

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

/**
 * Reads the timers from the core's local copy and again whenever the core
 * says they changed. The other devices come from the clipboard's send
 * targets: the person's other active devices, which needs no list.
 */
export function useTimersCopy(bridge: Bridge): TimersCopy {
  const [timers, setTimers] = useState<HouseholdTimer[]>([]);
  const [now, setNow] = useState(() => Date.now());
  const [deviceId, setDeviceId] = useState<string | undefined>();
  const [otherDevices, setOtherDevices] = useState<ClipboardSendTarget[]>(() => [
    ...heardDevices.values(),
  ]);

  useEffect(() => {
    let live = true;
    const read = () => {
      bridge
        .request("device_copy.timers_read", {})
        .then((envelope) => {
          if (live && envelope.type === "device_copy.timers") {
            setTimers(bodyOf<DeviceTimers>(envelope).timers);
          }
        })
        .catch(() => {});
    };
    read();
    const stop = bridge.on("device_copy.timers_changed", read);
    // The numbers of the running timers count down.
    const tick = setInterval(() => setNow(Date.now()), 1000);
    return () => {
      live = false;
      stop();
      clearInterval(tick);
    };
  }, [bridge]);

  useEffect(() => {
    let live = true;
    bridge
      .request("device_copy.identity_read", {})
      .then((envelope) => {
        if (live && envelope.type === "device_copy.identity") {
          setDeviceId(bodyOf<DeviceIdentity>(envelope).device_id);
        }
      })
      .catch(() => {});
    bridge
      .request("clipboard.send_targets_read", {})
      .then((envelope) => {
        if (live && envelope.type === "clipboard.send_targets") {
          const targets = bodyOf<ClipboardSendTargets>(envelope).send_targets;
          for (const target of targets) {
            heardDevices.set(target.device_id, target);
          }
          setOtherDevices(targets);
        }
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [bridge]);

  return { timers, now, deviceId, otherDevices };
}
