import type { Bridge, DeviceTimers, GlanceBar } from "@heem/bridge";
import { glanceBarsToProps } from "@heem/screens";
import type { GlanceBarProps } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import { useSession } from "../screens/useSession";
import { watchGlanceBars } from "./lastGlanceBars";

// The snapshot is kept under the id of the device that received it, so a tablet
// paired again to another household never shows the earlier one's bars. It moves
// to the device copy when the contract for it exists.
const STORAGE_KEY_PREFIX = "heem.glance_bars.";

function readSaved(deviceId: string): GlanceBar[] {
  try {
    const text = localStorage.getItem(STORAGE_KEY_PREFIX + deviceId);
    return text ? (JSON.parse(text) as GlanceBar[]) : [];
  } catch {
    return [];
  }
}

function save(deviceId: string, bars: GlanceBar[]): void {
  try {
    localStorage.setItem(STORAGE_KEY_PREFIX + deviceId, JSON.stringify(bars));
  } catch {
    // The bars still show; they are only not kept for the next start.
  }
}

/**
 * The glance bars for the shelf. The last `glance.bars` the server sent is
 * kept on the device, so the bars show while home cannot be reached. Until the
 * device's id is known, no kept snapshot is read. The Stop of a ringing bar
 * stops the timer on this device's copy.
 */
export function useGlanceBars(bridge: Bridge, now: Date): GlanceBarProps[] {
  const { deviceId } = useSession(bridge);
  const [bars, setBars] = useState<GlanceBar[]>([]);
  useEffect(() => {
    const store = watchGlanceBars(bridge);
    const show = (sent: GlanceBar[]) => {
      setBars(sent);
      if (deviceId) save(deviceId, sent);
    };
    if (store.latest) show(store.latest);
    else setBars(deviceId ? readSaved(deviceId) : []);
    store.listeners.add(show);
    return () => {
      store.listeners.delete(show);
    };
  }, [bridge, deviceId]);
  return useMemo(
    () =>
      glanceBarsToProps(bars, now, (timerId) => {
        // As the Timers screen does: the occurrence that rings here is the
        // one named by this device's own copy (`rang_due_at`), which a repeat
        // has already moved past on the bar.
        bridge
          .request("device_copy.timers_read", {})
          .then((answer) => {
            if (answer.type !== "device_copy.timers") return;
            const entry = (answer.body as DeviceTimers).timers.find(
              (one) => one.timer.timer_id === timerId,
            );
            const dueAt = entry?.rang_due_at;
            if (entry?.state !== "ringing" || dueAt === undefined) return;
            bridge.send("device_copy.timer_stop", {
              timer_id: timerId,
              due_at: dueAt,
            });
          })
          .catch(() => {});
      }),
    [bars, now, bridge],
  );
}
