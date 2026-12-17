import type {
  Bridge,
  DeviceLayout,
  DeviceLists,
  DevicePeople,
  DevicePerson,
  DevicePersonPhoto,
  DeviceTimers,
  HouseholdList,
  Notification,
} from "@heem/bridge";
import { A2uiScreen } from "@heem/ui";
import { useEffect, useMemo, useState } from "react";
import { isSnoozed } from "../src/overview/sections";
import { useNotifications } from "../src/overview/useNotifications";
import { bundledLayouts } from "./bundled";
import { listDataModel } from "./listData";
import { listsDataModel, peopleData } from "./listsData";
import { timersDataModel } from "./timersData";

export type TimerAction = "stop" | "snooze";

/** How long a ringing alarm snoozed from its card stays quiet. */
const ALARM_SNOOZE_MS = 10 * 60 * 1000;

export type BundledLayoutScreenProps = {
  /** Our screen's name: `timers`, `lists`, or `list` for one open list. */
  screen: "timers" | "lists" | "list";
  /**
   * Pass the notification hub's bridge (apps/client notificationHub) so rings
   * that arrived before the screen opened are replayed.
   */
  bridge: Bridge;
  /** The open list of the `list` screen. */
  listId?: string;
  /**
   * The data model, from the caller. Without it the screen reads the core's
   * copy and builds the model itself.
   */
  dataModel?: Record<string, unknown>;
  /**
   * Every touch on something that has an action, with the action's name and
   * context. Without it the screen handles `timer.stop` and `timer.snooze`
   * through the ring notifications and ignores the rest.
   */
  onAction?: (name: string, context: Record<string, unknown>) => void;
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

/** The people of the household and their photos, from the core's copy. */
function usePeople(bridge: Bridge, enabled: boolean) {
  const [people, setPeople] = useState<DevicePerson[]>([]);
  const [photos, setPhotos] = useState<Record<string, string>>({});
  useEffect(() => {
    if (!enabled) return;
    let live = true;
    bridge
      .request("device_copy.people_read", {})
      .then((envelope) => {
        if (!live || envelope.type !== "device_copy.people") return;
        const read = bodyOf<DevicePeople>(envelope).people;
        setPeople(read);
        for (const person of read.filter((entry) => entry.has_photo)) {
          bridge
            .request("device_copy.person_photo_read", {
              person_id: person.person_id,
            })
            .then((reply) => {
              if (!live || reply.type !== "device_copy.person_photo") return;
              const photo = bodyOf<DevicePersonPhoto>(reply);
              if (!photo.photo_base64) return;
              const address = `data:${photo.content_type ?? "image/jpeg"};base64,${photo.photo_base64}`;
              setPhotos((held) => ({ ...held, [person.person_id]: address }));
            })
            .catch(() => {});
        }
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [bridge, enabled]);
  return useMemo(() => peopleData(people, photos), [people, photos]);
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
  listId,
  dataModel: given,
  onAction: onGivenAction,
}: BundledLayoutScreenProps) {
  const kept = useLayout(screen, bridge);
  // A kept layout that fails to draw is dropped for the bundled one.
  const [failed, setFailed] = useState<unknown>(undefined);
  const bundled = bundledLayouts[screen]?.a2ui_layout ?? [];
  const layout = failed === kept ? bundled : kept;
  // A caller that gives its own data model reads nothing here.
  const reads = given === undefined;
  const { timers, now } = useTimers(bridge, reads && screen === "timers");
  const lists = useLists(bridge, reads && screen !== "timers");
  const people = usePeople(bridge, reads && screen === "lists");
  const notifications = useNotifications(bridge);
  const rings = useMemo(
    () => waitingRings(notifications, now),
    [notifications, now],
  );
  const built = useMemo(() => {
    if (screen === "list") {
      return listDataModel(lists.find((entry) => entry.list_id === listId));
    }
    if (screen === "lists") return listsDataModel(lists, people);
    const ringing = new Set<string>();
    for (const entry of rings) {
      if (entry.timer_ring) ringing.add(entry.timer_ring.timer_id);
    }
    return timersDataModel(timers, now, ringing);
  }, [screen, listId, timers, now, lists, people, rings]);
  const dataModel = given ?? built;
  return (
    <A2uiScreen
      layout={layout}
      dataModel={dataModel}
      onLayoutError={() => {
        if (layout !== bundled) setFailed(kept);
      }}
      onAction={(name, context) => {
        if (onGivenAction) {
          onGivenAction(name, context);
          return;
        }
        const timerId = context.timer_id;
        if (typeof timerId !== "string") return;
        if (name !== "timer.stop" && name !== "timer.snooze") return;
        // Of the open rings for this timer, act on the latest one.
        let ring: (typeof rings)[number] | undefined;
        for (const entry of rings) {
          if (entry.timer_ring?.timer_id !== timerId) continue;
          if (
            !ring ||
            (entry.timer_ring.due_at ?? 0) > (ring.timer_ring?.due_at ?? 0)
          ) {
            ring = entry;
          }
        }
        if (!ring) return;
        if (name === "timer.stop") {
          bridge.send("notifications.acted", {
            notification_id: ring.notification_id,
            action: { type: "acknowledge" },
          });
          return;
        }
        // A ringing alarm returns after 10 minutes. Any other ring names no
        // time, and the server uses its default.
        const isAlarm = timers.some(
          (entry) =>
            entry.timer.timer_id === timerId && entry.timer.kind === "alarm",
        );
        bridge.send("notifications.acted", {
          notification_id: ring.notification_id,
          action: isAlarm
            ? { type: "snooze", until: Date.now() + ALARM_SNOOZE_MS }
            : { type: "snooze" },
        });
      }}
    />
  );
}
