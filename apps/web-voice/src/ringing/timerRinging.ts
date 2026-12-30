// What rings on this page: the timers and alarms of its own copy, and those that
// home sends because another device was silent. It says what is really heard, and
// what has to show.
import type { NotificationFeed } from "@heem/app-frame";
import type {
  Bridge,
  DeviceSoundingRing,
  DeviceTimerRings,
  Notification,
  NotificationActed,
  NotificationDelivered,
} from "@heem/bridge";
import { clockWords, timelineTime } from "@heem/screens";
import type { BrowserSystemNotifications } from "../browserPlatform/systemNotifications";
import type { SetUpAs } from "../session";
import type { RingPlayer } from "../sound/ringPlayer";

/** A ring sounds for this long, as on the desktop. Its card stays. */
export const SOUNDS_FOR_MS = 5 * 60_000;

/** Most rings are heard before this: until then nothing says that one is not. */
export const QUIET_AFTER_MS = 1000;

/** A stop or a snooze that the core did not keep by then: it rings again. */
export const ANSWERED_WAIT_MS = 5000;

/** How long a snooze lasts, on every client. */
export const SNOOZE_MS = 10 * 60_000;

const LOOK_EVERY_MS = 250;

/** One that has to show. */
export type ShownRing = {
  /** One occurrence. It is another one after a snooze. */
  ringKey: string;
  timerKind: "timer" | "alarm";
  label: string;
  /** The time of the alarm, or when the timer was due. */
  time: string;
  isMissed: boolean;
  /** Nobody hears it, and a touch would change that. */
  needsTouch: boolean;
};

export type ShownRings = {
  /** The newest first. */
  rings: readonly ShownRing[];
  /** Something is set to ring here, and the browser wants a touch before that. */
  needsTouchFirst: boolean;
};

type Ring = Omit<ShownRing, "isMissed" | "needsTouch"> & {
  timerId: string;
  dueAt: number;
  /** Since when it has to ring. */
  dueSince: number;
  state: "due" | "ringing" | "missed";
  /** Until when it sounds. Not known for one that nobody heard yet. */
  soundsUntil?: number;
  /** Given for a ring of home, which is answered there. */
  notificationId?: string;
};

/**
 * Whether home delivers a ring to this very device, to sound here. One that rings
 * elsewhere is only listed: it comes as `notifications.changed`. A silent delivery
 * only shows something that the list has.
 */
export const isRingForHere = ({
  notification,
  arrival,
}: NotificationDelivered) =>
  notification.kind === "timer" &&
  notification.timer_ring !== undefined &&
  notification.forwarded_from === undefined &&
  notification.section !== "settled" &&
  arrival !== "silent";

/** The feed for the cards of the frame, without the rings that have their own. */
export const withoutRings = (feed: NotificationFeed): NotificationFeed => ({
  ...feed,
  onDelivered: (handler) =>
    feed.onDelivered((delivered) => {
      if (!isRingForHere(delivered)) handler(delivered);
    }),
});

function ringOfHome(notification: Notification, deliveredAt: number): Ring {
  const { notification_id, timer_ring, title, body } = notification;
  const { timer_id = "", due_at = deliveredAt } = timer_ring ?? {};
  // Home tells a timer and an alarm apart by the text only: that of an alarm is
  // its time.
  const isAlarm = /^\d{2}:\d{2}$/.test(body);
  return {
    ringKey: `${timer_id} ${due_at} home ${deliveredAt}`,
    timerId: timer_id,
    dueAt: due_at,
    dueSince: deliveredAt,
    timerKind: isAlarm ? "alarm" : "timer",
    label: title,
    time: isAlarm ? body : timelineTime(due_at),
    state: "ringing",
    soundsUntil: deliveredAt + SOUNDS_FOR_MS,
    notificationId: notification_id,
  };
}

const ringsOfCopy = ({ rings }: DeviceTimerRings): Ring[] =>
  rings.map((ring) => ({
    ringKey: `${ring.timer_id} ${ring.due_at} ${ring.due_since}`,
    timerId: ring.timer_id,
    dueAt: ring.due_at,
    dueSince: ring.due_since,
    timerKind: ring.timer_kind === "alarm" ? "alarm" : "timer",
    label: ring.label,
    time:
      ring.minute_of_day === undefined
        ? timelineTime(ring.due_at)
        : clockWords(ring.minute_of_day),
    state: ring.ring_state,
    soundsUntil:
      ring.ring_state === "ringing" && ring.rang_at !== undefined
        ? ring.rang_at + SOUNDS_FOR_MS
        : undefined,
  }));

export type TimerRinging = ReturnType<typeof createTimerRinging>;

export function createTimerRinging({
  bridge,
  feed,
  player,
  page,
  place,
  systemNotifications,
}: {
  bridge: Bridge;
  feed: Pick<NotificationFeed, "onDelivered" | "onChanged" | "onRemoved">;
  player: RingPlayer;
  page: Document;
  place: {
    /** This tab has the web app, also while it is out of view. */
    isHere(): boolean;
    subscribe(listener: () => void): () => void;
  };
  systemNotifications: Pick<
    BrowserSystemNotifications,
    "showRing" | "takeDownRing" | "takeDownOldRings"
  >;
}) {
  const listeners = new Set<() => void>();
  let isClosed = false;
  let setUpAs: SetUpAs | undefined;
  let copy: DeviceTimerRings = { rings: [], has_timer_to_ring: false };
  /** By the id of the notification. */
  const fromHome = new Map<string, Ring>();
  /** The rings that were answered here, each until when that is waited for. */
  const answered = new Map<string, number>();
  /** Since when each ring that has to sound is heard, or is not. */
  const heardSince = new Map<string, number>();
  const quietSince = new Map<string, number>();
  /** It stays when the sound stops, so that no ring sounds for longer in all. */
  const firstHeardAt = new Map<string, number>();
  /** The rings that the browser was asked to show, by the key of the ring. */
  const inSystem = new Map<string, string>();
  /** The same of an earlier page: the browser may still show these. */
  const leftInSystem = new Map<string, string>();
  let hasReadCopy = false;
  let hasLookedForLeft = false;
  /** Home has this browser signed in on the open connection. */
  let isConnected = false;
  /**
   * What was answered to home, by the id of the notification, until home says that
   * it has it. Without a connection nothing else keeps it.
   */
  const untaken = new Map<string, NotificationActed>();
  let ticking: ReturnType<typeof setInterval> | undefined;
  let toldSounding = "[]";
  let shown: ShownRings = { rings: [], needsTouchFirst: false };
  let shownText = JSON.stringify(shown);

  /** Everything that rings here now, the newest first. */
  const ringsNow = (now: number): Ring[] => {
    if (isClosed || !setUpAs || !place.isHere()) return [];
    const own = ringsOfCopy(copy);
    // One that rings from the copy too is one ring.
    const others = [...fromHome.values()].filter(
      ({ timerId, dueAt }) =>
        !own.some((ring) => ring.timerId === timerId && ring.dueAt === dueAt),
    );
    return [...own, ...others]
      .filter(({ ringKey }) => (answered.get(ringKey) ?? 0) <= now)
      .sort((one, other) => other.dueSince - one.dueSince);
  };

  const hasToSound = ({ ringKey, soundsUntil }: Ring, now: number) =>
    now < (soundsUntil ?? (firstHeardAt.get(ringKey) ?? now) + SOUNDS_FOR_MS);

  const tellSounding = (rings: Ring[]) => {
    const sounding_rings: DeviceSoundingRing[] = [];
    for (const { ringKey, timerId, dueAt, notificationId } of rings) {
      const sounding_since = heardSince.get(ringKey);
      // The core knows nothing of a ring of home.
      if (sounding_since === undefined || notificationId !== undefined)
        continue;
      sounding_rings.push({ timer_id: timerId, due_at: dueAt, sounding_since });
    }
    const text = JSON.stringify(sounding_rings);
    if (text === toldSounding) return;
    toldSounding = text;
    bridge.send("device_copy.timers_sounding", { sounding_rings });
  };

  const followSystem = (rings: Ring[]) => {
    const idOf = ({ timerId, dueAt }: Ring) => `${timerId} ${dueAt}`;
    if (setUpAs === "personal" && hasReadCopy && !hasLookedForLeft) {
      hasLookedForLeft = true;
      for (const ring of rings) leftInSystem.set(ring.ringKey, idOf(ring));
      systemNotifications.takeDownOldRings([...leftInSystem.values()]);
    }
    for (const taken of [inSystem, leftInSystem]) {
      for (const [ringKey, id] of taken) {
        if (rings.some((ring) => ring.ringKey === ringKey)) continue;
        taken.delete(ringKey);
        systemNotifications.takeDownRing(id);
      }
    }
    if (setUpAs !== "personal" || page.visibilityState === "visible") return;
    for (const ring of rings) {
      const { ringKey, timerKind, label, time } = ring;
      if (inSystem.has(ringKey)) continue;
      const id = idOf(ring);
      inSystem.set(ringKey, id);
      systemNotifications.showRing({
        id,
        title: label || (timerKind === "alarm" ? "Alarm" : "Timer"),
        body: time,
        isSilent: heardSince.has(ringKey),
      });
    }
  };

  const isQuiet = ({ ringKey }: Ring, now: number) =>
    now - (quietSince.get(ringKey) ?? now) >= QUIET_AFTER_MS;

  /** `rings`: without one that may be heard in a moment. */
  const show = (rings: Ring[], now: number, isAnyDue: boolean) => {
    const next: ShownRings = {
      rings: rings.map((ring) => ({
        ringKey: ring.ringKey,
        timerKind: ring.timerKind,
        label: ring.label,
        time: ring.time,
        isMissed: ring.state === "missed" && !heardSince.has(ring.ringKey),
        needsTouch: isQuiet(ring, now) && hasToSound(ring, now),
      })),
      needsTouchFirst:
        setUpAs !== undefined &&
        copy.has_timer_to_ring &&
        player.isBlocked() &&
        !isAnyDue,
    };
    const text = JSON.stringify(next);
    if (text === shownText) return;
    shownText = text;
    shown = next;
    for (const listener of [...listeners]) listener();
  };

  /** Call it after every change, and now and then while something rings. */
  const update = () => {
    const now = Date.now();
    const rings = ringsNow(now);
    const sounding = rings.filter((ring) => hasToSound(ring, now));
    if (sounding.length > 0) player.start();
    else player.stop();

    const isHeard = player.isHeard();
    const keys = new Set(sounding.map(({ ringKey }) => ringKey));
    for (const since of [heardSince, quietSince]) {
      for (const key of since.keys()) if (!keys.has(key)) since.delete(key);
    }
    for (const { ringKey, state, dueSince } of sounding) {
      if (isHeard) {
        quietSince.delete(ringKey);
        if (!heardSince.has(ringKey)) {
          heardSince.set(ringKey, Math.max(now, dueSince));
        }
        if (!firstHeardAt.has(ringKey)) firstHeardAt.set(ringKey, now);
      } else {
        heardSince.delete(ringKey);
        if (!quietSince.has(ringKey)) {
          quietSince.set(ringKey, state === "ringing" ? now : dueSince);
        }
      }
    }
    if (!isClosed) tellSounding(rings);
    const toShow = rings.filter(
      (ring) =>
        ring.state !== "due" ||
        heardSince.has(ring.ringKey) ||
        isQuiet(ring, now),
    );
    followSystem(toShow);
    show(toShow, now, rings.length > 0);

    const isBusy = !isClosed && copy.rings.length + fromHome.size > 0;
    if (isBusy) ticking ??= setInterval(update, LOOK_EVERY_MS);
    else {
      clearInterval(ticking);
      ticking = undefined;
      answered.clear();
      firstHeardAt.clear();
    }
  };

  const answer = (ringKey: string, how: "stop" | "snooze") => {
    const now = Date.now();
    const ring = ringsNow(now).find((one) => one.ringKey === ringKey);
    if (!ring) return;
    const { timerId, dueAt, notificationId } = ring;
    if (notificationId === undefined) {
      answered.set(ringKey, now + ANSWERED_WAIT_MS);
      bridge.send(
        how === "stop" ? "device_copy.timer_stop" : "device_copy.timer_snooze",
        { timer_id: timerId, due_at: dueAt },
      );
    } else {
      const acted: NotificationActed = {
        notification_id: notificationId,
        action:
          how === "stop"
            ? { type: "acknowledge" }
            : // Without a time home takes the next morning.
              { type: "snooze", until: now + SNOOZE_MS },
        acted_at: now,
      };
      untaken.set(notificationId, acted);
      if (isConnected) bridge.send("notifications.acted", acted);
    }
    // Also the one of home for the same occurrence: it is one ring.
    for (const [id, other] of fromHome) {
      if (other.timerId === timerId && other.dueAt === dueAt) {
        fromHome.delete(id);
      }
    }
    update();
    // The touch counts for what rings later, once nothing would sound by it.
    if (ringsNow(now).length === 0) player.tryAtTouch();
  };

  /**
   * Home is back. It may have settled the ring meanwhile, and says so only later:
   * it then takes no snooze, and a stop from before a later snooze ends nothing.
   */
  const sendUntaken = () => {
    for (const acted of untaken.values()) {
      const { action } = acted;
      // A snooze that is over by now would end nothing.
      const isLate =
        action.type === "snooze" && (action.until ?? 0) <= Date.now();
      if (!isLate) bridge.send("notifications.acted", acted);
    }
    untaken.clear();
  };

  /** A delivery comes again until home knows that it arrived. */
  const heardDeliveries = new Set<string>();
  const stops = [
    bridge.on("device_copy.timer_rings", (told) => {
      copy = told;
      hasReadCopy = true;
      update();
    }),
    bridge.on("session.welcome", ({ device }) => {
      isConnected = device !== undefined;
      if (isConnected) sendUntaken();
    }),
    bridge.on("signin.granted", () => {
      isConnected = true;
    }),
    bridge.on("session.connect_failed", () => {
      isConnected = false;
    }),
    feed.onDelivered((delivered) => {
      const { notification, delivery_id } = delivered;
      if (!isRingForHere(delivered) || heardDeliveries.has(delivery_id)) return;
      heardDeliveries.add(delivery_id);
      const ring = ringOfHome(notification, Date.now());
      fromHome.set(notification.notification_id, ring);
      update();
    }),
    feed.onChanged(({ notification }) => {
      const { notification_id, section, snoozed_until } = notification;
      // After a snooze home delivers it again.
      const isOver = section === "settled" || (snoozed_until ?? 0) > Date.now();
      if (!isOver) return;
      untaken.delete(notification_id);
      if (fromHome.delete(notification_id)) update();
    }),
    feed.onRemoved(({ notification_id }) => {
      untaken.delete(notification_id);
      if (fromHome.delete(notification_id)) update();
    }),
    player.subscribe(update),
    place.subscribe(update),
  ];
  page.addEventListener("visibilitychange", update);
  // `timer_rings` is the answer too. It rejects only when the bridge is closed.
  bridge.request("device_copy.timer_rings_read", {}).catch(() => {});

  return {
    get: () => shown,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** Whose page it is. Nothing rings while it is nobody's, as after a removal. */
    follow(next: SetUpAs | undefined) {
      if (next === setUpAs) return;
      setUpAs = next;
      if (!next) untaken.clear();
      update();
    },
    stop: (ringKey: string) => answer(ringKey, "stop"),
    snooze: (ringKey: string) => answer(ringKey, "snooze"),
    /** Call it at a touch. */
    turnOnSound: player.tryAtTouch,
    /** Silent at once. Call it before the bridge is closed. */
    close() {
      setUpAs = undefined;
      update();
      isClosed = true;
      clearInterval(ticking);
      for (const stop of stops) stop();
      page.removeEventListener("visibilitychange", update);
      player.close();
      listeners.clear();
    },
  };
}
