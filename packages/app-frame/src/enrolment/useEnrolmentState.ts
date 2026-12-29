import type { Bridge, DeviceEnrolment, EnrolmentState } from "@heem/bridge";
import { useEffect, useState } from "react";

/**
 * The core's copy of what is recorded of the person's voice: read at start and
 * again when it changes. Undefined until the first answer.
 */
export function useEnrolmentState(bridge: Bridge): EnrolmentState | undefined {
  const [state, setState] = useState<EnrolmentState>();
  useEffect(() => {
    let live = true;
    const read = () => {
      bridge
        .request("device_copy.enrolment_read", {})
        .then((envelope) => {
          if (!live || envelope.type !== "device_copy.enrolment") return;
          const { state: copy } = envelope.body as DeviceEnrolment;
          if (copy) setState(copy);
        })
        .catch(() => {});
    };
    read();
    const stop = bridge.on("device_copy.enrolment_changed", read);
    return () => {
      live = false;
      stop();
    };
  }, [bridge]);
  return state;
}
