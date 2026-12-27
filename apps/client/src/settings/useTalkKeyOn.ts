import { useEffect, useState } from "react";
import type { ListeningApi } from "./listening";

/** Whether a push-to-talk key is held now, or the toggle is on. */
export function useTalkKeyOn(api: ListeningApi): boolean {
  const [on, setOn] = useState(false);
  useEffect(() => {
    let current = true;
    let eventSeen = false;
    const stop = api.onStatus(
      (status) => {
        eventSeen = true;
        setOn(status.talkKeyOn);
      },
      () => {
        api
          .read()
          .then((status) => current && !eventSeen && setOn(status.talkKeyOn))
          .catch(() => {});
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  return on;
}
