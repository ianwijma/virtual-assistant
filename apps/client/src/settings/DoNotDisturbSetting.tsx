import { Setting, Toggle } from "@heem/ui";
import { useEffect, useState } from "react";
import type { PhoneSettingsApi } from "./phoneSettings";

/** The words a search finds the row by. */
export const doNotDisturbWords = {
  title: "Ring through Do Not Disturb",
  description:
    "Alarms and timers, also when you blocked alarms there. Android asks for your permission.",
};

/**
 * Whether an alarm rings while Do Not Disturb blocks alarms (decision 2353).
 * On a phone only. It acts at once, and opens Android's page to allow it.
 */
export function DoNotDisturbSetting({ api }: { api: PhoneSettingsApi }) {
  const [rings, setRings] = useState(false);
  useEffect(() => {
    let stopped = false;
    api
      .ringsThroughDoNotDisturb()
      .then((read) => {
        if (!stopped) setRings(read);
      })
      .catch(() => {});
    return () => {
      stopped = true;
    };
  }, [api]);
  return (
    <Setting {...doNotDisturbWords}>
      <Toggle
        aria-label={doNotDisturbWords.title}
        checked={rings}
        onCheckedChange={(on) => {
          setRings(on);
          api
            .ringThroughDoNotDisturb(on)
            .then(() => {
              if (on) api.allowThroughDoNotDisturb();
            })
            .catch(() => setRings(!on));
        }}
      />
    </Setting>
  );
}
