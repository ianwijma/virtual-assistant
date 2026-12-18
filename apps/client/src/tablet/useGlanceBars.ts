import type { Bridge, GlanceBar } from "@heem/bridge";
import { glanceBarsToProps } from "@heem/screens";
import type { GlanceBarProps } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";

const STORAGE_KEY = "heem.glance_bars";

function readSaved(): GlanceBar[] {
  try {
    const text = localStorage.getItem(STORAGE_KEY);
    return text ? (JSON.parse(text) as GlanceBar[]) : [];
  } catch {
    return [];
  }
}

function save(bars: GlanceBar[]): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(bars));
  } catch {
    // The bars still show; they are only not kept for the next start.
  }
}

/**
 * The glance bars for the shelf. The last `glance.bars` the server sent is
 * kept on the device, so the bars show while home cannot be reached. The
 * Stop of a ringing bar stops the timer on this device's copy.
 */
export function useGlanceBars(bridge: Bridge, now: Date): GlanceBarProps[] {
  const [bars, setBars] = useState<GlanceBar[]>(readSaved);
  useEffect(
    () =>
      bridge.on("glance.bars", (body) => {
        setBars(body.bars);
        save(body.bars);
      }),
    [bridge],
  );
  return useMemo(
    () =>
      glanceBarsToProps(bars, now, (timerId) => {
        const bar = bars.find(
          (entry) =>
            (entry.fact.fact_kind === "alarm" ||
              entry.fact.fact_kind === "timer") &&
            entry.fact.timer_id === timerId,
        );
        const fact = bar?.fact;
        const dueAt =
          fact?.fact_kind === "alarm" || fact?.fact_kind === "timer"
            ? (fact.due_at ?? bar?.applies_at)
            : undefined;
        if (dueAt === undefined) return;
        bridge.send("device_copy.timer_stop", {
          timer_id: timerId,
          due_at: dueAt,
        });
      }),
    [bars, now, bridge],
  );
}
