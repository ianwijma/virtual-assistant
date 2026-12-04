import { useState } from "react";
import { openBridge } from "./bridge";
import { ChatScreen } from "./chat/ChatScreen";
import { watchAssignedAssistant } from "./chat/conversation";
import { SetupScreen } from "./setup/SetupScreen";

type Screen = "setup" | "chat";

// One bridge for the whole run of the app.
const bridge = openBridge();
// The server names the assistants right after the grant, before the chat
// screen exists, so listen from the start.
watchAssignedAssistant(bridge);

/** The set-up (five panes), then the chat. `walk` goes through them by itself. */
export function App(props: { walk?: boolean }) {
  const walk = props.walk ?? false;
  const [screen, setScreen] = useState<Screen>("setup");

  if (screen === "setup") {
    return (
      <SetupScreen
        bridge={bridge}
        walk={walk}
        onGranted={() => setScreen("chat")}
      />
    );
  }
  return <ChatScreen bridge={bridge} walk={walk} />;
}
