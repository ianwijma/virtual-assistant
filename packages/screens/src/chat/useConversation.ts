import type { Bridge, DeviceState } from "@heem/bridge";
import type { ConversationEntry } from "@heem/ui";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  type AssistantLines,
  applyVoiceText,
  conversationEntries,
  linesOf,
} from "./conversationLines";

/**
 * The live conversation with one assistant: the lines of `voice.text`, what
 * the device is doing and whether it is muted. Memory only: it is sent and
 * forgotten, the kept history comes later from sync.
 */
export function useConversation(bridge: Bridge, assistantId: string) {
  const [kept, setKept] = useState<AssistantLines>({
    assistantId,
    lines: [],
  });
  // Another assistant shows its own conversation, which starts empty.
  const lines = linesOf(kept, assistantId);
  const [deviceState, setDeviceState] = useState<DeviceState>("idle");
  const [muted, setMuted] = useState(false);

  // Line numbers start at 1 again in each conversation: `voice.closed` ends one.
  const conversation = useRef(0);

  useEffect(() => {
    const stops = [
      bridge.on("voice.text", (message) => {
        const number = conversation.current;
        setKept((current) => ({
          assistantId,
          lines: applyVoiceText(linesOf(current, assistantId), message, number),
        }));
      }),
      bridge.on("voice.state", (message) => {
        setDeviceState(message.state);
        setMuted(message.muted ?? false);
      }),
      bridge.on("voice.closed", () => {
        conversation.current += 1;
        setDeviceState("idle");
        setMuted(false);
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge, assistantId]);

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
