import { Button, Setting, Toggle } from "@heem/ui";
import { useEffect, useState } from "react";
import type { PhoneSettingsApi } from "./phoneSettings";

/**
 * Only while Android keeps a ringing alarm from showing: it sounds, and its
 * buttons are in the app. Asked again when the person comes back to the app.
 */
export function AlarmsHiddenRow({ api }: { api: PhoneSettingsApi }) {
  const [canShow, setCanShow] = useState(true);
  useEffect(() => {
    let stopped = false;
    const ask = () => {
      if (document.visibilityState !== "visible") return;
      api
        .canShowAlarms()
        .then((can) => {
          if (!stopped) setCanShow(can);
        })
        .catch(() => {});
    };
    ask();
    document.addEventListener("visibilitychange", ask);
    return () => {
      stopped = true;
      document.removeEventListener("visibilitychange", ask);
    };
  }, [api]);
  if (canShow) return null;
  return (
    <Setting
      title="Alarms cannot show on the lock screen"
      description="They ring, but Android hides them. Open Heem to stop one, or allow its notifications."
    >
      <Button size="small" onClick={() => api.openAppSettings()}>
        Open settings
      </Button>
    </Setting>
  );
}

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
