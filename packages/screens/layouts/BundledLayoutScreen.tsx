import type { Bridge, DeviceLayout, DeviceTimers } from "@heem/bridge";
import { A2uiScreen } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import { bundledLayouts } from "./bundled";
import { timersDataModel } from "./timersData";

export type TimerAction = "stop" | "snooze";

export type BundledLayoutScreenProps = {
  /** Our screen's name: `timers` or `lists`. */
  screen: "timers" | "lists";
  bridge: Bridge;
  /**
   * The person touched Stop or Snooze on a ringing card. Stop is an
   * acknowledge and Snooze a snooze of the ring's notification, sent with
   * `notifications.acted`. The timers the core holds do not name that
   * notification, so the caller says how to find it.
   */
  onTimerAction?: (action: TimerAction, timerId: string) => void;
  /** Data for the lists layout, until the core holds the lists. */
  listsData?: Record<string, unknown>;
};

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
  onTimerAction,
  listsData,
}: BundledLayoutScreenProps) {
  const layout = useLayout(screen, bridge);
  const { timers, now } = useTimers(bridge, screen === "timers");
  const dataModel = useMemo(
    () =>
      screen === "timers" ? timersDataModel(timers, now) : (listsData ?? {}),
    [screen, timers, now, listsData],
  );
  return (
    <A2uiScreen
      layout={layout}
      dataModel={dataModel}
      onAction={(name, context) => {
        const timerId = context.timer_id;
        if (typeof timerId !== "string") return;
        if (name === "timer.stop") onTimerAction?.("stop", timerId);
        if (name === "timer.snooze") onTimerAction?.("snooze", timerId);
      }}
    />
  );
}
