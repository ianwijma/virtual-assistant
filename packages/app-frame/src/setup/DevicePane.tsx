import { Desktop } from "@heem/assets/icons";
import type {
  Bridge,
  DeviceKind,
  Granted,
  WaitingRegistration,
} from "@heem/bridge";
import { Banner, Field, Keys } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { SetupPane } from "./Pane";
import { register } from "./pairing";
import { RoomField } from "./RoomField";
import { findRooms, roomForRegistering } from "./rooms";
import { useWalk, walkVariant } from "./useWalk";
import { WaitingPane } from "./WaitingPane";

/**
 * The last pane: the device's name and its room. Continue
 * registers the device. A household device may then wait for an admin.
 */
export function DevicePane(props: {
  bridge: Bridge;
  step: number;
  steps: number;
  walk: boolean;
  kind: DeviceKind;
  /** The keys that open the launcher here. None on a device without one. */
  launcherKeys?: string[];
  onBack: () => void;
  /**
   * The server granted the device. The set-up decides what comes next (the
   * voice step or the app); the pane keeps waiting until it has.
   */
  onGranted: (granted: Granted) => void;
  /**
   * False: the server does not tell its rooms to this device, which asks an
   * admin to join. The room is then sent as it is typed.
   */
  mayReadRooms?: boolean;
  /** Done first, each time this device registers. Rejects with why not. */
  beforeRegister?: () => Promise<void>;
  /**
   * An admin has to approve: the page keeps this, and shows the waiting. Until
   * then the pane keeps waiting. Without it the pane shows it.
   */
  onWaiting?: (registration: WaitingRegistration) => void;
}) {
  const { bridge, walk, mayReadRooms = true } = props;
  const platform = usePlatform();
  const [deviceName, setDeviceName] = useState(walk ? "Desk" : "");
  // The `rooms` walk stays on this pane with the suggestions open.
  const roomsWalk = walk && walkVariant === "rooms";
  const [room, setRoom] = useState(
    import.meta.env.DEV && walk && !roomsWalk ? "Living room" : "",
  );
  // The server's rooms: none until they arrive, even late. Nothing waits
  // for them; a room typed before they come is matched when registering.
  const [rooms, setRooms] = useState<string[]>([]);
  const pendingRooms = useRef<Promise<string[] | null>>(Promise.resolve(null));
  useEffect(() => {
    if (!mayReadRooms) return;
    let current = true;
    const pending = findRooms(bridge);
    pendingRooms.current = pending;
    pending.then((found) => found && current && setRooms(found));
    return () => {
      current = false;
    };
  }, [bridge, mayReadRooms]);
  const [busy, setBusy] = useState(false);
  const [approval, setApproval] = useState(false);
  const [problem, setProblem] = useState("");

  const finish = async () => {
    setBusy(true);
    setProblem("");
    try {
      await props.beforeRegister?.();
      const matched = mayReadRooms
        ? await roomForRegistering(
            pendingRooms.current,
            () => {
              const again = findRooms(bridge);
              pendingRooms.current = again;
              again.then((list) => list && setRooms(list));
              return again;
            },
            room,
          )
        : room.trim();
      const registered = await register(bridge, platform, {
        kind: props.kind,
        deviceName,
        room: matched || undefined,
      });
      if (registered.state === "granted") props.onGranted(registered.granted);
      // `not_saved`: the page says so, in place of the set-up.
      else if (registered.state === "waiting") {
        if (!props.onWaiting) return setApproval(true);
        props.onWaiting({
          waiting_token: registered.waitingToken,
          device_name: deviceName,
          ...(matched ? { room_name: matched } : {}),
        });
      }
    } catch (error) {
      setProblem(String(error));
      setBusy(false);
    }
  };

  // Waiting for approval: the server grants on the open connection.
  const { onGranted } = props;
  useEffect(() => {
    if (!approval) return;
    return bridge.on("signin.granted", (granted) => onGranted(granted));
  }, [approval, bridge, onGranted]);

  useWalk(walk, roomsWalk ? null : "device", finish);

  if (approval) return <WaitingPane step={props.step} steps={props.steps} />;

  return (
    <SetupPane
      step={props.step}
      steps={props.steps}
      symbol={Desktop}
      title="Name this device"
      lead="Its name and room tell your devices apart."
      onBack={props.onBack}
      continueOff={deviceName.trim() === ""}
      waiting={busy}
      onContinue={finish}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      <Field
        label="Device name"
        value={deviceName}
        onValueChange={setDeviceName}
      />
      {mayReadRooms ? (
        <RoomField
          rooms={rooms}
          value={room}
          onValueChange={setRoom}
          openAtStart={roomsWalk}
        />
      ) : (
        <Field label="Room" value={room} onValueChange={setRoom} />
      )}
      {props.launcherKeys ? (
        <p className="m-[0] flex flex-wrap items-center justify-center gap-2 rounded-md bg-accent/15 px-pad py-3 type-body text-text">
          Open Heem from any app with
          <Keys keys={props.launcherKeys} />
        </p>
      ) : null}
    </SetupPane>
  );
}
