import { Button, Field } from "@heem/ui";
import { useEffect, useState } from "react";
import { Pane } from "./Pane";

/** Step one: where the server is and what this device is called. */
export function SetupScreen(props: {
  walk: boolean;
  onContinue: (deviceName: string) => void;
}) {
  const [serverAddress, setServerAddress] = useState("heem.local");
  const [deviceName, setDeviceName] = useState("Desk");
  const { walk, onContinue } = props;

  useEffect(() => {
    if (!walk) return;
    const timer = setTimeout(() => onContinue("Desk"), 2500);
    return () => clearTimeout(timer);
  }, [walk, onContinue]);

  return (
    <Pane step={0} steps={2} title="Set up this device">
      <Field
        label="Server address"
        value={serverAddress}
        onValueChange={setServerAddress}
      />
      <Field
        label="Device name"
        value={deviceName}
        onValueChange={setDeviceName}
      />
      <Button kind="primary" block onClick={() => onContinue(deviceName)}>
        Continue
      </Button>
    </Pane>
  );
}
