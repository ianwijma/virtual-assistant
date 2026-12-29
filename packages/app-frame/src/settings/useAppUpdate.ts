import { useEffect, useState } from "react";
import type { AppUpdateApi, AppUpdateStatus } from "./appUpdate";

/**
 * The status of the app's own update: read once, then followed. Undefined
 * without the api, before the first read, and where the app does not update
 * itself, so that nothing of it shows there.
 */
export function useAppUpdate(
  api: AppUpdateApi | undefined,
): AppUpdateStatus | undefined {
  const [status, setStatus] = useState<AppUpdateStatus>();
  useEffect(() => {
    if (!api) return;
    let current = true;
    let eventSeen = false;
    const stop = api.onStatus(
      (next) => {
        eventSeen = true;
        setStatus(next);
      },
      () => {
        api
          .read()
          .then((next) => current && !eventSeen && setStatus(next))
          .catch((error) => console.warn("app update: no status", error));
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  return api && status?.supported ? status : undefined;
}
