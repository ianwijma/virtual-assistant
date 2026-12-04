import { ArrowUp } from "@heem/assets/icons";
import type { Bridge, DeviceState } from "@heem/bridge";
import { Bubble, Chat, Field, RoundButton } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import {
  applyVoiceText,
  assignedAssistant,
  type ConversationLine,
  firstAssistant,
  sendTyped,
} from "./conversation";

const WALK_TEXT = "Add eggs to the shopping list";

/** The typed conversation: the lines, and a bar to type in. */
export function ChatScreen(props: { bridge: Bridge; walk: boolean }) {
  const { bridge, walk } = props;
  const [lines, setLines] = useState<ConversationLine[]>([]);
  const [deviceState, setDeviceState] = useState<DeviceState>("idle");
  const [typed, setTyped] = useState(walk ? WALK_TEXT : "");
  // Typing waits until the server has named an assistant.
  const [assistant, setAssistant] = useState(() => assignedAssistant(bridge));
  const hasAssistant = assistant !== undefined && assistant !== "";

  useEffect(() => {
    const stopText = bridge.on("voice.text", (body) =>
      setLines((before) => applyVoiceText(before, body)),
    );
    const stopState = bridge.on("voice.state", (body) =>
      setDeviceState(body.state),
    );
    // The first assistant is stored by the app; this only shows it arrived.
    const stopAssigned = bridge.on("assistants.assigned", (body) => {
      const id = firstAssistant(body);
      if (id) setAssistant((before) => before ?? id);
    });
    // One may have arrived before this listener: check the stored value now.
    const known = assignedAssistant(bridge);
    if (known) setAssistant((before) => before ?? known);
    return () => {
      stopText();
      stopState();
      stopAssigned();
    };
  }, [bridge]);

  const send = (text: string) => {
    if (text.trim() === "" || !assistant) return;
    sendTyped(bridge, text.trim(), assistant);
    setTyped("");
  };

  // Walk mode: send the typed text once, after 2.5 s.
  const walkSend = useRef(send);
  walkSend.current = send;
  useEffect(() => {
    if (!walk) return;
    const timer = setTimeout(() => walkSend.current(WALK_TEXT), 2500);
    return () => clearTimeout(timer);
  }, [walk]);
  const lastLine = lines[lines.length - 1];
  const waiting =
    deviceState === "thinking" &&
    (lastLine === undefined || lastLine.from === "typed");

  return (
    <div className="mx-auto flex h-screen w-full max-w-2xl flex-col gap-4 p-6">
      <Chat className="min-h-0 flex-1 overflow-y-auto">
        {lines.map((line) => (
          <Bubble
            key={line.line}
            side={line.from === "typed" ? "me" : "assistant"}
          >
            {line.text}
          </Bubble>
        ))}
        {waiting && <Bubble side="assistant" waiting />}
      </Chat>
      <div className="flex items-center gap-2">
        <Field
          className="flex-1"
          aria-label="Message"
          placeholder={
            hasAssistant ? "Type a message" : "Waiting for your assistant"
          }
          disabled={!hasAssistant}
          value={typed}
          onValueChange={setTyped}
          onKeyDown={(event) => {
            if (event.key === "Enter") send(typed);
          }}
        />
        <RoundButton
          kind="primary"
          aria-label="Send"
          disabled={!hasAssistant}
          icon={<ArrowUp />}
          onClick={() => send(typed)}
        />
      </div>
    </div>
  );
}
