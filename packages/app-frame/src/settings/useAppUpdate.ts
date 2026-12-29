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
    // Two parts of the desktop may send at once: an older status that comes
    // later is dropped.
    const show = (next: AppUpdateStatus) =>
      setStatus((shown) =>
        shown && shown.revision > next.revision ? shown : next,
      );
    const stop = api.onStatus(show, () => {
      api
        .read()
        .then((next) => current && show(next))
        .catch((error) => console.warn("app update: no status", error));
    });
    return () => {
      current = false;
      stop();
    };
  }, [api]);
  return api && status?.supported ? status : undefined;
}
