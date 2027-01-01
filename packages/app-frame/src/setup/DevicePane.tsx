import { Desktop } from "@heem/assets/icons";
import type { Bridge, DeviceKind, ExistingDevice, Granted } from "@heem/bridge";
import { Banner, Button, Keys, Sheet, SheetLayer } from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { usePlatform } from "../platform/PlatformProvider";
import { DeviceNameField } from "./DeviceNameField";
import { type DeviceChoice, findExistingDevices } from "./existingDevices";
import { SetupPane } from "./Pane";
import { register } from "./pairing";
import { RoomField } from "./RoomField";
import { findRooms, roomForRegistering } from "./rooms";
import { useWalk, walkVariant } from "./useWalk";

/** A chosen device that is online, and what the fields held before it. */
type OnlineQuestion = {
  device: ExistingDevice;
  nameBefore: string;
  roomBefore: string;
};

/**
 * The last pane: the device's name and its room. The name field searches the
 * existing devices, whose place this one can take. Continue registers the
 * device. An admin approved a household device before this.
 */
export function DevicePane(props: {
  bridge: Bridge;
  step: number;
  steps: number;
  walk: boolean;
  kind: DeviceKind;
  /** Of the approved request of a household device. */
  waitingToken?: string;
  /** The keys that open the launcher here. None on a device without one. */
  launcherKeys?: string[];
  /** Left out: there is no way back from here. */
  onBack?: () => void;
  /** Takes the request of a household device back. Left out: it cannot now. */
  onStartOver?: () => void;
  /** One line about what did not work outside this pane. */
  problem?: string;
  /**
   * The server granted the device. The set-up decides what comes next (the
   * voice step or the app); the pane keeps waiting until it has.
   */
  onGranted: (granted: Granted) => void;
}) {
  const { bridge, walk } = props;
  const platform = usePlatform();
  // The `rooms` walk stays on this pane with the suggestions open.
  const roomsWalk = walk && walkVariant === "rooms";
  const [deviceName, setDeviceName] = useState(walk ? "Desk" : "");
  const [choice, setChoice] = useState<DeviceChoice | undefined>(
    walk ? { kind: "new" } : undefined,
  );
  const [question, setQuestion] = useState<OnlineQuestion>();
  const [room, setRoom] = useState(
    import.meta.env.DEV && walk && !roomsWalk ? "Living room" : "",
  );
  // What the server has: none until it arrives, even late. Nothing waits for
  // it; a room typed before its list comes is matched when registering.
  const [devices, setDevices] = useState<ExistingDevice[]>([]);
  const [rooms, setRooms] = useState<string[]>([]);
  const pendingRooms = useRef<Promise<string[] | null>>(Promise.resolve(null));
  const isShown = useRef(true);
  const readDevices = useCallback(async () => {
    const found = await findExistingDevices(bridge);
    if (found && isShown.current) setDevices(found);
  }, [bridge]);
  const readRooms = useCallback(() => {
    const pending = findRooms(bridge);
    pendingRooms.current = pending;
    void pending.then((found) => found && isShown.current && setRooms(found));
    return pending;
  }, [bridge]);
  useEffect(() => {
    isShown.current = true;
    const readBoth = () => {
      void readDevices();
      void readRooms();
    };
    readBoth();
    // After a lost connection a household device may read them only once home
    // has said again that it is approved.
    const stop = bridge.on("signin.approved", readBoth);
    return () => {
      isShown.current = false;
      stop();
    };
  }, [bridge, readDevices, readRooms]);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");

  const typeName = (name: string) => {
    // The room that came with the device goes with it, unless it was changed.
    if (choice?.kind === "existing" && room === (choice.device.room_name ?? ""))
      setRoom("");
    setDeviceName(name);
    setChoice(undefined);
    setProblem("");
  };
  const choose = (chosen: DeviceChoice) => {
    setProblem("");
    if (chosen.kind === "new") {
      setChoice(chosen);
      return;
    }
    const { device } = chosen;
    setDeviceName(device.device_name);
    setRoom(device.room_name ?? "");
    if (device.connected) {
      setChoice(undefined);
      setQuestion({ device, nameBefore: deviceName, roomBefore: room });
    } else setChoice(chosen);
  };
  const answer = (isYes: boolean) => {
    if (!question) return;
    setQuestion(undefined);
    if (isYes) {
      setChoice({ kind: "existing", device: question.device });
      return;
    }
    setDeviceName(question.nameBefore);
    setRoom(question.roomBefore);
  };

  const finish = async () => {
    if (!choice) return;
    setBusy(true);
    setProblem("");
    try {
      const matched = await roomForRegistering(
        pendingRooms.current,
        readRooms,
        room,
      );
      const registered = await register(bridge, platform, {
        kind: props.kind,
        deviceName: deviceName.trim(),
        room: matched || undefined,
        waitingToken: props.waitingToken,
        existingDevice:
          choice.kind === "existing" ? choice.device.device : undefined,
      });
      if (registered.state === "granted") props.onGranted(registered.granted);
      else if (registered.state === "device_not_available") {
        setChoice(undefined);
        setProblem("That device is no longer available. Choose again.");
        setBusy(false);
        await readDevices();
      }
      // `not_saved`: the page says so, in place of the set-up.
    } catch (error) {
      setProblem(String(error));
      setBusy(false);
    }
  };

  useWalk(walk, roomsWalk ? null : "device", finish);

  // The sheet keeps its words while it closes.
  const asked = useRef("");
  if (question) asked.current = question.device.device_name;
  const shownProblem = problem || props.problem;

  return (
    <>
      <SetupPane
        step={props.step}
        steps={props.steps}
        symbol={Desktop}
        title="Name this device"
        lead="Its name and room tell your devices apart."
        onBack={props.onBack}
        continueOff={choice === undefined}
        waiting={busy}
        onContinue={finish}
        quietLink={
          props.onStartOver && !busy
            ? { label: "Start over", onClick: props.onStartOver }
            : undefined
        }
      >
        {shownProblem ? <Banner kind="error">{shownProblem}</Banner> : null}
        <DeviceNameField
          devices={devices}
          value={deviceName}
          onValueChange={typeName}
          choice={choice}
          onChoose={choose}
        />
        <RoomField
          rooms={rooms}
          value={room}
          onValueChange={setRoom}
          openAtStart={roomsWalk}
        />
        {props.launcherKeys ? (
          <p className="m-[0] flex flex-wrap items-center justify-center gap-2 rounded-md bg-accent/15 px-pad py-3 type-body text-text">
            Open Heem from any app with
            <Keys keys={props.launcherKeys} />
          </p>
        ) : null}
      </SetupPane>
      {/* Over the whole screen, also when the pane is scrolled. */}
      <SheetLayer
        open={question !== undefined}
        onDismiss={() => answer(false)}
        className="fixed!"
      >
        <Sheet
          title={`Use ${asked.current} here?`}
          actions={
            <>
              <Button onClick={() => answer(false)}>Cancel</Button>
              <Button kind="primary" onClick={() => answer(true)}>
                Use it here
              </Button>
            </>
          }
        >
          <p className="type-body m-[0] text-text-2">
            {asked.current} is online now. It is signed out there, and this
            device takes its place.
          </p>
        </Sheet>
      </SheetLayer>
    </>
  );
}
