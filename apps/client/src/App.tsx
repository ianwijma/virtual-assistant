import { useCallback, useState } from "react";
import { openBridge } from "./bridge";
import { ChatScreen } from "./chat/ChatScreen";
import { PairingScreen } from "./setup/PairingScreen";
import { SetupScreen } from "./setup/SetupScreen";

type Screen = "setup" | "pairing" | "chat";

// One bridge for the whole run of the app.
const bridge = openBridge();

/** The three screens in order: set-up, pairing, chat. `walk` goes through them by itself. */
export function App(props: { walk?: boolean }) {
  const walk = props.walk ?? false;
  const [screen, setScreen] = useState<Screen>("setup");
  const [deviceName, setDeviceName] = useState("Desk");

  const continueToPairing = useCallback((name: string) => {
    setDeviceName(name);
    setScreen("pairing");
  }, []);

  if (screen === "setup") {
    return <SetupScreen walk={walk} onContinue={continueToPairing} />;
  }
  if (screen === "pairing") {
    return (
      <PairingScreen
        bridge={bridge}
        deviceName={deviceName}
        walk={walk}
        onGranted={() => setScreen("chat")}
      />
    );
  }
  return <ChatScreen bridge={bridge} walk={walk} />;
}
