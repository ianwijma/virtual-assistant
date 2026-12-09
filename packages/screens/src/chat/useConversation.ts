import type { Bridge, DeviceState } from "@heem/bridge";
import type { ConversationEntry } from "@heem/ui";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  applyVoiceText,
  type ConversationLine,
  conversationEntries,
} from "./conversationLines";

/**
 * The live conversation with one assistant: the lines of `voice.text`, what
 * the device is doing and whether it is muted. Memory only: it is sent and
 * forgotten, the kept history comes later from sync.
 */
export function useConversation(bridge: Bridge, assistantId: string) {
  const [lines, setLines] = useState<ConversationLine[]>([]);
  const [deviceState, setDeviceState] = useState<DeviceState>("idle");
  const [muted, setMuted] = useState(false);

  useEffect(() => {
    const stops = [
      bridge.on("voice.text", (message) =>
        setLines((current) => applyVoiceText(current, message)),
      ),
      bridge.on("voice.state", (message) => {
        setDeviceState(message.state);
        setMuted(message.muted ?? false);
      }),
      bridge.on("voice.closed", () => {
        setDeviceState("idle");
        setMuted(false);
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  const entries: ConversationEntry[] = useMemo(
    () => conversationEntries(lines),
    [lines],
  );

  const sendTyped = useCallback(
    (text: string) => {
      bridge.send("voice.typed", { assistant: assistantId, text });
    },
    [bridge, assistantId],
  );

  return { entries, deviceState, muted, sendTyped };
}
