import type { Bridge } from "@heem/bridge";
import { useEnrolmentState } from "./useEnrolmentState";

/** Whether the person's voice is recorded. Undefined until the core has said so. */
export function useVoiceRecorded(bridge: Bridge): boolean | undefined {
  const state = useEnrolmentState(bridge);
  return state ? state.recorded_since !== undefined : undefined;
}
