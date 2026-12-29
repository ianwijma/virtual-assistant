import { useEffect, useState } from "react";
import {
  firstStartStatus,
  type ListeningApi,
  type ListeningStatus,
} from "./listening";

/**
 * The listening as it is now, such as whether a push-to-talk key is held. That
 * of a first start until it is read, and without an api (a phone).
 */
export function useListeningNow(
  api: ListeningApi | undefined,
): ListeningStatus {
  const [now, setNow] = useState(firstStartStatus);
  useEffect(() => {
    if (!api) return;
    let current = true;
    let eventSeen = false;
    const stop = api.onStatus(
      (status) => {
        eventSeen = true;
        setNow(status);
      },
      () => {
        api
          .read()
          .then((status) => current && !eventSeen && setNow(status))
          .catch(() => {});
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  return now;
}
