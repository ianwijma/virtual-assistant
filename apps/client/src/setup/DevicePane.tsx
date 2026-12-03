import { Desktop } from "@heem/assets/icons";
import type { Bridge, DeviceKind, Granted } from "@heem/bridge";
import { Banner, Field, Loader, Setting, Surface, Toggle } from "@heem/ui";
import { useEffect, useState } from "react";
import { SetupPane } from "./Pane";
import { register } from "./pairing";
import { useWalk } from "./useWalk";

/**
 * The last pane: the device's name, its room and the microphone. Continue
 * registers the device. A household device may then wait for an admin.
 */
export function DevicePane(props: {
  bridge: Bridge;
  step: number;
  steps: number;
  walk: boolean;
  kind: DeviceKind;
  onBack: () => void;
  onGranted: (granted: Granted) => void;
}) {
  const { bridge, walk } = props;
  const [deviceName, setDeviceName] = useState(walk ? "Desk" : "");
  // There is no list of rooms yet, so the room is typed.
  const [room, setRoom] = useState(walk ? "Living room" : "");
  const [microphone, setMicrophone] = useState(false);
  const [busy, setBusy] = useState(false);
  const [approval, setApproval] = useState(false);
  const [problem, setProblem] = useState("");

  const finish = async () => {
    setBusy(true);
    setProblem("");
    try {
      const registered = await register(bridge, {
        kind: props.kind,
        deviceName,
        room,
        microphone,
      });
      if (registered.state === "granted") props.onGranted(registered.granted);
      else setApproval(true);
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

  useWalk(walk, "device", finish);

  if (approval) {
    return (
      <SetupPane
        step={props.step}
        steps={props.steps}
        symbol={Desktop}
        title="Waiting for approval"
        lead="An admin of the household approves this device."
      >
        <div className="flex items-center justify-center text-text-2">
          <Loader />
        </div>
      </SetupPane>
    );
  }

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
      <Field label="Room" value={room} onValueChange={setRoom} />
      <Surface level={2}>
        <Setting
          title="Microphone"
          description="Lets you talk to the assistant."
        >
          <Toggle
            aria-label="Microphone"
            checked={microphone}
            onCheckedChange={setMicrophone}
          />
        </Setting>
      </Surface>
    </SetupPane>
  );
}
