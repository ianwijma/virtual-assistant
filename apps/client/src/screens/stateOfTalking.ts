import type { DeviceState } from "@heem/bridge";
import type { CallState } from "@heem/ui";
import type { ListeningStatus } from "../settings/listening";

/** What of this computer's sound does not work. */
export type MissingSound = Pick<
  ListeningStatus,
  "microphoneMissing" | "speakerMissing"
>;

/**
 * The state that is shown while the assistant is talked to. What does not work
 * goes before what the server thinks happens: nobody talks to a computer that
 * hears nothing, or waits for an answer that makes no sound, without knowing it.
 */
export function stateOfTalking(
  deviceState: DeviceState,
  { muted, listens }: { muted: boolean; listens: boolean },
  missing?: MissingSound,
): Exclude<CallState, "asking" | "closing"> {
  if (deviceState === "speaking" && missing?.speakerMissing)
    return "no_speaker";
  if (muted) return "muted";
  if (deviceState === "speaking" || deviceState === "thinking")
    return deviceState;
  if (missing?.microphoneMissing) return "no_microphone";
  return listens ? "listening" : "ready";
}
