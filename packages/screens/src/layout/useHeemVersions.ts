import type { Bridge } from "@heem/bridge";
import type { HeemVersions } from "@heem/ui";
import { useEffect, useState } from "react";
import { onWelcome } from "../quiet/welcome";

/** Put in by each app's build: see `scripts/heem-version.ts`. */
declare const __HEEM_VERSION__: string | undefined;

const appVersion =
  typeof __HEEM_VERSION__ === "string" ? __HEEM_VERSION__ : "development";

/**
 * The version of this app and of the server, for the foot of a menu. The
 * server's is the one of its last welcome, also while it cannot be reached.
 */
export function useHeemVersions(bridge: Bridge): HeemVersions {
  const [serverVersion, setServerVersion] = useState<string>();
  useEffect(
    () =>
      onWelcome(bridge, (welcome) => setServerVersion(welcome.server_version)),
    [bridge],
  );
  return { appVersion, serverVersion };
}
