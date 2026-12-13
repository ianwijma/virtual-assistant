import type {
  Bridge,
  DeviceLayout,
  DeviceLists,
  DeviceTimers,
  HouseholdList,
  Notification,
} from "@heem/bridge";
import { A2uiScreen } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import { isSnoozed } from "../src/overview/sections";
import { useNotifications } from "../src/overview/useNotifications";
import { bundledLayouts } from "./bundled";
import { listsDataModel } from "./listsData";
import { timersDataModel } from "./timersData";

export type TimerAction = "stop" | "snooze";

export type BundledLayoutScreenProps = {
  /** Our screen's name: `timers` or `lists`. */
  screen: "timers" | "lists";
  bridge: Bridge;
};

/** The lists the core's copy holds; read again when they change. */
function useLists(bridge: Bridge, enabled: boolean) {
  const [lists, setLists] = useState<HouseholdList[]>([]);
  useEffect(() => {
    if (!enabled) return;
    let live = true;
    const read = () => {
      bridge
        .request("device_copy.lists_read", {})
        .then((envelope) => {
          if (live && envelope.type === "device_copy.lists") {
            setLists(bodyOf<DeviceLists>(envelope).lists);
          }
        })
        .catch(() => {});
    };
    read();
    const stop = bridge.on("device_copy.lists_changed", read);
    return () => {
      live = false;
      stop();
    };
  }, [bridge, enabled]);
  return lists;
}

/** Ring notifications that still wait: not settled and not snoozed. */
function waitingRings(notifications: readonly Notification[], now: number) {
  return notifications.filter(
    (entry) =>
      entry.timer_ring !== undefined &&
      entry.section !== "settled" &&
      !isSnoozed(entry, now),
  );
}

function bodyOf<T>(envelope: { body: unknown }): T {
  return envelope.body as T;
}

/** The layout the core holds for a screen: a newer one from the server, or the bundled one. */
function useLayout(screen: string, bridge: Bridge) {
  const [layout, setLayout] = useState<Record<string, unknown>[]>(
    () => bundledLayouts[screen]?.a2ui_layout ?? [],
  );
  useEffect(() => {
    let live = true;
    const read = () => {
      bridge
        .request("device_copy.layout_read", { screen })
        .then((envelope) => {
          if (!live || envelope.type !== "device_copy.layout") return;
          const held = bodyOf<DeviceLayout>(envelope);
          if (Array.isArray(held.a2ui_layout)) {
            setLayout(held.a2ui_layout as Record<string, unknown>[]);
          }
        })
        .catch(() => {});
    };
    read();
    const stop = bridge.on("device_copy.layouts_changed", (body) => {
      if (body.screen === screen) read();
    });
    return () => {
      live = false;
      stop();
    };
  }, [bridge, screen]);
  return layout;
}

function useTimers(bridge: Bridge, enabled: boolean) {
  const [timers, setTimers] = useState<DeviceTimers["timers"]>([]);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!enabled) return;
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
  }, [bridge, enabled]);
  return { timers, now };
}

/**
 * One of our screens drawn from its layout. The data comes from the core's
 * local copy, so the screen still shows with the server away.
 */
export function BundledLayoutScreen({
  screen,
  bridge,
}: BundledLayoutScreenProps) {
  const layout = useLayout(screen, bridge);
  const { timers, now } = useTimers(bridge, screen === "timers");
  const lists = useLists(bridge, screen === "lists");
  const notifications = useNotifications(bridge);
  const rings = useMemo(
    () => waitingRings(notifications, now),
    [notifications, now],
  );
  const dataModel = useMemo(() => {
    if (screen === "lists") return listsDataModel(lists);
    const ringing = new Set<string>();
    for (const entry of rings) {
      if (entry.timer_ring) ringing.add(entry.timer_ring.timer_id);
    }
    return timersDataModel(timers, now, ringing);
  }, [screen, timers, now, lists, rings]);
  return (
    <A2uiScreen
      layout={layout}
      dataModel={dataModel}
      onAction={(name, context) => {
        const timerId = context.timer_id;
        if (typeof timerId !== "string") return;
        if (name !== "timer.stop" && name !== "timer.snooze") return;
        const ring = rings.find(
          (entry) => entry.timer_ring?.timer_id === timerId,
        );
        if (!ring) return;
        // Snooze names no time: the server snoozes until tomorrow morning.
        bridge.send("notifications.acted", {
          notification_id: ring.notification_id,
          action: { type: name === "timer.stop" ? "acknowledge" : "snooze" },
        });
      }}
    />
  );
}
