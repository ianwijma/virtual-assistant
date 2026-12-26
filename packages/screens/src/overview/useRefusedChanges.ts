import type {
  Bridge,
  DeviceRefusedChange,
  DeviceRefusedChangeSettled,
} from "@heem/bridge";
import { useCallback, useRef, useState } from "react";
import { useQuietState } from "../quiet/quietState";

export type RefusedChanges = {
  /** The changes that wait for the person's choice, the newest first. */
  changes: readonly DeviceRefusedChange[];
  /** The last choice could not be carried out. */
  failed: boolean;
  /** Keep what stands, or dismiss. */
  keep: (changeId: string) => void;
  /** Make the person's own change again. */
  useMine: (changeId: string) => void;
};

/**
 * The changes the server refused, kept by the device until the person chooses.
 * They are read with the sync state, which the core says to read again after
 * each choice.
 */
export function useRefusedChanges(bridge: Bridge): RefusedChanges {
  const { refusedChanges } = useQuietState(bridge);
  const [failed, setFailed] = useState(false);
  const underWay = useRef(false);
  const choose = useCallback(
    (
      type:
        | "device_copy.refused_change_dismiss"
        | "device_copy.refused_change_use_mine",
      changeId: string,
    ) => {
      // A press while a choice is carried out is the same press twice.
      if (underWay.current) return;
      underWay.current = true;
      setFailed(false);
      bridge
        .request(type, { change_id: changeId })
        .then(
          (reply) =>
            setFailed(!(reply.body as DeviceRefusedChangeSettled).settled),
          () => setFailed(true),
        )
        .finally(() => {
          underWay.current = false;
        });
    },
    [bridge],
  );
  const keep = useCallback(
    (changeId: string) =>
      choose("device_copy.refused_change_dismiss", changeId),
    [choose],
  );
  const useMine = useCallback(
    (changeId: string) =>
      choose("device_copy.refused_change_use_mine", changeId),
    [choose],
  );
  return {
    changes: refusedChanges,
    // Without a card there is nothing left that failed.
    failed: failed && refusedChanges.length > 0,
    keep,
    useMine,
  };
}
