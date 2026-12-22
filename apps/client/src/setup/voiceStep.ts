import type {
  Bridge,
  DeviceEnrolment,
  DeviceKind,
  EnrolmentState,
} from "@heem/bridge";

/** How long the set-up waits for the core's copy of the voice. */
const stateLimitMilliseconds = 2000;

/**
 * Whether the last pane of the set-up, "Teach your assistant your voice",
 * shows. It is for a person's own device, and left out when the server already
 * has the voice. When the state is not known, the pane is left out.
 */
export function showsVoiceStep(
  kind: DeviceKind,
  state: EnrolmentState | undefined,
): boolean {
  return (
    kind === "personal" &&
    state !== undefined &&
    state.recorded_since === undefined
  );
}

/** The core's copy of the voice state, or undefined when it does not come in time. */
export async function readVoiceState(
  bridge: Bridge,
  limitMilliseconds = stateLimitMilliseconds,
): Promise<EnrolmentState | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<undefined>((resolve) => {
    timer = setTimeout(() => resolve(undefined), limitMilliseconds);
  });
  const answer = bridge
    .request("device_copy.enrolment_read", {})
    .then((envelope) =>
      envelope.type === "device_copy.enrolment"
        ? (envelope.body as DeviceEnrolment).state
        : undefined,
    )
    .catch(() => undefined);
  try {
    return await Promise.race([answer, late]);
  } finally {
    clearTimeout(timer);
  }
}
