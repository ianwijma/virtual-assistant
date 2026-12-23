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

/**
 * The core's copy of the voice state, or undefined when it does not come in
 * time. The copy has no state until the server's state has arrived, so the
 * read comes back without one at first: it is read again each time the copy
 * changes, until a state is there or the limit is up.
 */
export function readVoiceState(
  bridge: Bridge,
  limitMilliseconds = stateLimitMilliseconds,
): Promise<EnrolmentState | undefined> {
  return new Promise((resolve) => {
    let done = false;
    const finish = (state: EnrolmentState | undefined) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      stopListening();
      resolve(state);
    };
    const read = () => {
      bridge
        .request("device_copy.enrolment_read", {})
        .then((envelope) => {
          if (envelope.type !== "device_copy.enrolment") return;
          const { state } = envelope.body as DeviceEnrolment;
          if (state) finish(state);
        })
        .catch(() => {});
    };
    const stopListening = bridge.on("device_copy.enrolment_changed", read);
    const timer = setTimeout(() => finish(undefined), limitMilliseconds);
    read();
  });
}
