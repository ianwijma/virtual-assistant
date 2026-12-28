// The timers and alarms that ring on this desktop, each as a card that stays
// until the ring ends. The sound is the desktop's own (sounds/alarm.rs).

import { Alarm, Timer } from "@heem/assets/icons";
import type {
  Bridge,
  DeviceIdentity,
  DeviceTimers,
  HouseholdTimer,
} from "@heem/bridge";
import { Icon } from "@heem/ui";
import { useEffect, useState } from "react";
import { rejectsDevice } from "../rejectsDevice";
import { type CardDetail, withDetail } from "./cardDetail";
import type { CardEntry } from "./NotificationCards";

/** An occurrence that rings on this device. */
export type RingingTimer = {
  timerId: string;
  kind: "timer" | "alarm";
  label: string;
  /** The moment it was due: the occurrence a stop names. */
  dueAt: number;
};

/**
 * The timers that ring on this device, the newest ring first. The copy also
 * shows one that rings on another device as ringing: that one is left out.
 */
export function ringingHere(
  timers: readonly HouseholdTimer[],
  deviceId: string | undefined,
): RingingTimer[] {
  const ringing: RingingTimer[] = [];
  for (const { timer, state, rang_due_at } of timers) {
    if (state !== "ringing" || rang_due_at === undefined) continue;
    if ((timer.ring_on ?? timer.set_on) !== deviceId) continue;
    // A reminder is a notification of the server, with a card of its own.
    if (timer.kind === "reminder") continue;
    ringing.push({
      timerId: timer.timer_id,
      kind: timer.kind,
      label: timer.label,
      dueAt: rang_due_at,
    });
  }
  return ringing.sort((one, other) => other.dueAt - one.dueAt);
}

/** What a click on the card does, by this device's setting. */
async function clickCard(bridge: Bridge, ring: RingingTimer) {
  const { invoke } = await import("@tauri-apps/api/core");
  const choice = await invoke<string>("timer_card_click").catch(() => "stop");
  if (choice === "open_timers") {
    await invoke("launcher_hand_over", {
      command: { command: "open_area", area_key: "timers" },
    });
    return;
  }
  bridge.send("device_copy.timer_stop", {
    timer_id: ring.timerId,
    due_at: ring.dueAt,
  });
}

/** The card of a ringing timer, with this detail. A click works all the same. */
export function ringingEntry(
  ring: RingingTimer,
  onClick: () => void,
  detail: CardDetail = "everything",
): CardEntry {
  const alarm = ring.kind === "alarm";
  // Its label is what the person wrote.
  const who = {
    title: alarm ? "Alarm" : "Timer",
    text: alarm ? "The alarm goes off" : "The timer is done",
  };
  const entry = {
    ...who,
    id: `ringing-${ring.timerId}-${ring.dueAt}`,
    icon: <Icon icon={alarm ? Alarm : Timer} />,
    title: ring.label || who.title,
    time: "Ringing",
    onClick,
    className: "cursor-pointer",
  };
  return withDetail(entry, detail, who);
}

/**
 * The cards of the timers that ring here, read from the device's own copy: at
 * the start, so a timer that still rings shows after a restart too, and each
 * time the timers change, so a stop on any device takes the card away.
 */
export function useRingingTimers(
  bridge: Bridge,
  enabled = true,
  detail?: CardDetail,
): CardEntry[] {
  const [timers, setTimers] = useState<readonly HouseholdTimer[]>([]);
  const [deviceId, setDeviceId] = useState<string>();
  useEffect(() => {
    if (!enabled) return;
    let latest = 0;
    let removed = false;
    const read = () => {
      if (removed) return;
      latest += 1;
      const mine = latest;
      bridge
        .request("device_copy.timers_read", {})
        .then((answer) => {
          // An older answer that comes late never replaces a newer one.
          if (mine === latest && answer.type === "device_copy.timers")
            setTimers((answer.body as DeviceTimers).timers);
        })
        .catch((error) => console.warn("cards: could not read timers", error));
      bridge
        .request("device_copy.identity_read", {})
        .then((answer) => {
          if (mine === latest && answer.type === "device_copy.identity")
            setDeviceId((answer.body as DeviceIdentity).device_id);
        })
        .catch((error) => console.warn("cards: could not read who", error));
    };
    read();
    // A device the server no longer knows shows nothing of its old sign-in.
    const signedIn = (known: boolean) => {
      removed = !known;
      latest += 1;
      if (!known) setTimers([]);
      read();
    };
    const stops = [
      bridge.on("device_copy.timers_changed", read),
      bridge.on("session.welcome", (body) => {
        if (body.device || rejectsDevice(body)) signedIn(!!body.device);
      }),
      bridge.on("signin.granted", () => signedIn(true)),
    ];
    return () => {
      latest = -1;
      for (const stop of stops) stop();
      setTimers([]);
    };
  }, [bridge, enabled]);

  return ringingHere(timers, deviceId).map((ring) =>
    ringingEntry(
      ring,
      () => {
        clickCard(bridge, ring).catch((error) =>
          console.warn("cards: could not act on the timer", error),
        );
      },
      detail,
    ),
  );
}
